//! Bangla transcription on this device: the models, their downloads, and the
//! engine that runs them. Nothing in here sends audio or text anywhere.

mod engine;
mod models;
mod split;

pub(crate) use engine::{BanglaLocalEngine, BanglaScript};
pub(crate) use models::is_bangla_model;
pub use models::BanglaLocalModel;

use crate::bangla_transcription::{BanglaSttError, BanglaTranscript};
use crate::managers::model::{ModelManager, Transfer};
use crate::settings::{get_settings, write_settings, AppSettings, BanglaEngine};
use log::{error, info};
use serde::Serialize;
use specta::Type;
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};
use transcribe_cpp::CancelToken;

/// One on-device model as the settings window shows it.
#[derive(Clone, Debug, Serialize, Type)]
pub struct BanglaModelInfo {
    pub model: BanglaLocalModel,
    /// The id used by the shared download events.
    pub id: String,
    pub size_bytes: u64,
    pub is_downloaded: bool,
    pub is_downloading: bool,
    /// How much of an unfinished download is on disk.
    pub partial_bytes: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LocalModelState {
    Ready,
    Downloading { percentage: u8 },
    Missing,
}

/// Stops the engine when the caller gives up, for example after Escape.
struct CancelOnDrop(CancelToken);

impl Drop for CancelOnDrop {
    fn drop(&mut self) {
        self.0.cancel();
    }
}

/// Transcribe on a worker thread. Dropping the future cancels the work.
pub(crate) async fn transcribe(
    app: &AppHandle,
    model: BanglaLocalModel,
    script: BanglaScript,
    samples: Vec<f32>,
) -> Result<BanglaTranscript, BanglaSttError> {
    let engine = Arc::clone(&app.state::<Arc<BanglaLocalEngine>>());
    let cancel = CancelToken::new();
    let _guard = CancelOnDrop(cancel.clone());
    tauri::async_runtime::spawn_blocking(move || {
        engine.transcribe(model, script, &samples, &cancel)
    })
    .await
    .unwrap_or(Err(BanglaSttError::LocalEngine))
}

/// Whether the chosen model can be used now. While it is missing, another
/// download the user is waiting for is reported instead.
pub(crate) fn model_state(app: &AppHandle, settings: &AppSettings) -> LocalModelState {
    let models = app.state::<Arc<ModelManager>>();
    std::iter::once(settings.bangla_local_model)
        .chain(settings.bangla_pending_model)
        .map(|model| state_of(&info_of(&models, model)))
        .enumerate()
        // Only the chosen model counts as ready.
        .find(|(index, state)| match state {
            LocalModelState::Ready => *index == 0,
            LocalModelState::Downloading { .. } => true,
            LocalModelState::Missing => false,
        })
        .map_or(LocalModelState::Missing, |(_, state)| state)
}

fn state_of(info: &BanglaModelInfo) -> LocalModelState {
    if info.is_downloaded {
        LocalModelState::Ready
    } else if info.is_downloading {
        LocalModelState::Downloading {
            percentage: percentage(info.partial_bytes, info.size_bytes),
        }
    } else {
        LocalModelState::Missing
    }
}

fn percentage(done: u64, total: u64) -> u8 {
    // 100 would read as finished while the file is still being checked.
    (done.saturating_mul(100) / total.max(1)).min(99) as u8
}

fn info_of(models: &ModelManager, model: BanglaLocalModel) -> BanglaModelInfo {
    let entry = models.get_model_info(model.id());
    let is_downloaded = entry.as_ref().is_some_and(|entry| entry.is_downloaded);
    BanglaModelInfo {
        model,
        id: model.id().to_string(),
        size_bytes: model.file().size_bytes,
        is_downloaded,
        is_downloading: entry.is_some_and(|entry| entry.is_downloading),
        partial_bytes: if is_downloaded {
            0
        } else {
            models.partial_bytes(model.id())
        },
    }
}

pub(crate) fn list(app: &AppHandle) -> Vec<BanglaModelInfo> {
    let models = app.state::<Arc<ModelManager>>();
    BanglaLocalModel::ALL
        .into_iter()
        .map(|model| info_of(&models, model))
        .collect()
}

/// Download `model` in the background and switch to it once it is ready. Until
/// then the current choice keeps working.
pub(crate) fn start_download(app: &AppHandle, model: BanglaLocalModel) {
    let mut settings = get_settings(app);
    request_download(&mut settings, model);
    write_settings(app, settings);
    notify_settings_changed(app);

    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let models = Arc::clone(&app.state::<Arc<ModelManager>>());
        // One cancelled a moment ago may still be closing its file. One that is
        // still running needs nothing more; it switches over when it is done.
        while models.transfer(model.id()) == Some(Transfer::Stopping) {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        // The user may have cancelled again meanwhile.
        if get_settings(&app).bangla_pending_model != Some(model) {
            return;
        }
        match models.download_model(model.id()).await {
            Ok(()) => finish_download(&app, model),
            Err(error) => {
                error!("Bangla model download failed for {}: {error}", model.id());
                let reason = failure_reason(&error);
                // Only a lost connection is worth continuing at the next start.
                // The rest would download the same data again for nothing.
                if reason != INTERRUPTED {
                    forget_download(&app, model);
                }
                let _ = app.emit(
                    "model-download-failed",
                    serde_json::json!({
                        "model_id": model.id(),
                        "error": error.to_string(),
                        "reason": reason,
                    }),
                );
                notify_settings_changed(&app);
            }
        }
    });
}

/// Continue a download that was interrupted by quitting Kotha or by losing the
/// internet, and finish the switch if it completed just before Kotha closed.
pub(crate) fn resume_pending_download(app: &AppHandle) {
    if let Some(model) = get_settings(app).bangla_pending_model {
        info!("Resuming the Bangla model download: {}", model.id());
        start_download(app, model);
    }
}

fn finish_download(app: &AppHandle, model: BanglaLocalModel) {
    let ready = app
        .state::<Arc<ModelManager>>()
        .get_model_path(model.id())
        .is_ok();
    // A cancelled download also ends here, without a file.
    if !ready {
        return;
    }
    let mut settings = get_settings(app);
    if switch_when_ready(&mut settings, model) {
        write_settings(app, settings);
        crate::tray::set_bangla_setup_warning(app, false);
    }
    notify_settings_changed(app);
}

/// Stop the download and forget the plan to switch to it. What was downloaded
/// stays, so it can continue later.
pub(crate) fn cancel_download(app: &AppHandle, model: BanglaLocalModel) -> Result<(), String> {
    forget_download(app, model);
    notify_settings_changed(app);
    app.state::<Arc<ModelManager>>()
        .cancel_download(model.id())
        .map_err(|error| error.to_string())
}

fn forget_download(app: &AppHandle, model: BanglaLocalModel) {
    let mut settings = get_settings(app);
    if settings.bangla_pending_model == Some(model) {
        settings.bangla_pending_model = None;
        write_settings(app, settings);
    }
}

/// Use a model that is already on this device.
pub(crate) fn use_model(app: &AppHandle, model: BanglaLocalModel) -> Result<(), String> {
    app.state::<Arc<ModelManager>>()
        .get_model_path(model.id())
        .map_err(|error| error.to_string())?;
    let mut settings = get_settings(app);
    choose_on_device(&mut settings, model);
    write_settings(app, settings);
    crate::tray::set_bangla_setup_warning(app, false);
    Ok(())
}

pub(crate) fn use_online(app: &AppHandle) {
    let mut settings = get_settings(app);
    settings.bangla_engine = BanglaEngine::Online;
    // The download may finish, but it no longer switches Bangla over.
    settings.bangla_pending_model = None;
    write_settings(app, settings);
    crate::tray::set_bangla_setup_warning(app, false);
    app.state::<Arc<BanglaLocalEngine>>().unload_in_background();
}

/// Delete a model or an unfinished download. Bangla does not move online or to
/// another model by itself; the user is asked to choose.
pub(crate) fn delete(app: &AppHandle, model: BanglaLocalModel) -> Result<(), String> {
    // Windows cannot delete a file that is still in use.
    app.state::<Arc<BanglaLocalEngine>>().unload();
    app.state::<Arc<ModelManager>>()
        .delete_model(model.id())
        .map_err(|error| error.to_string())
}

/// Tell an open settings window that the backend changed a Bangla setting.
fn notify_settings_changed(app: &AppHandle) {
    let _ = app.emit(
        "settings-changed",
        serde_json::json!({ "setting": "bangla_engine" }),
    );
}

fn request_download(settings: &mut AppSettings, model: BanglaLocalModel) {
    settings.bangla_pending_model = Some(model);
    // Nothing to keep working meanwhile, so the pill can already show progress.
    if settings.bangla_engine == BanglaEngine::NotSet {
        settings.bangla_engine = BanglaEngine::OnDevice;
        settings.bangla_local_model = model;
    }
}

/// Whether the finished download is the one the user is waiting for.
fn switch_when_ready(settings: &mut AppSettings, model: BanglaLocalModel) -> bool {
    if settings.bangla_pending_model != Some(model) {
        return false;
    }
    choose_on_device(settings, model);
    true
}

fn choose_on_device(settings: &mut AppSettings, model: BanglaLocalModel) {
    settings.bangla_engine = BanglaEngine::OnDevice;
    settings.bangla_local_model = model;
    settings.bangla_pending_model = None;
}

pub(crate) const INTERRUPTED: &str = "interrupted";

/// Stable code for the settings window, which words the message.
pub(crate) fn failure_reason(error: &anyhow::Error) -> &'static str {
    let disk_full = error
        .downcast_ref::<std::io::Error>()
        .is_some_and(|error| error.kind() == std::io::ErrorKind::StorageFull)
        // Hugging Face downloads only pass the error on as text.
        || error.to_string().contains("StorageFull");
    if disk_full {
        "no_space"
    } else if error.to_string().contains("file is corrupt") {
        "corrupt"
    } else {
        INTERRUPTED
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::get_default_settings;

    fn info(is_downloaded: bool, is_downloading: bool, partial_bytes: u64) -> BanglaModelInfo {
        BanglaModelInfo {
            model: BanglaLocalModel::FlexSmall,
            id: String::new(),
            size_bytes: 1_000,
            is_downloaded,
            is_downloading,
            partial_bytes,
        }
    }

    #[test]
    fn progress_never_reads_as_finished() {
        let state = |partial| state_of(&info(false, true, partial));
        assert_eq!(state(0), LocalModelState::Downloading { percentage: 0 });
        assert_eq!(state(437), LocalModelState::Downloading { percentage: 43 });
        assert_eq!(
            state(1_000),
            LocalModelState::Downloading { percentage: 99 }
        );
        assert_eq!(state_of(&info(true, false, 0)), LocalModelState::Ready);
        assert_eq!(state_of(&info(false, false, 437)), LocalModelState::Missing);
        assert_eq!(percentage(5, 0), 99);
    }

    #[test]
    fn a_new_user_waits_for_the_download_on_device() {
        let mut settings = get_default_settings();
        assert_eq!(settings.bangla_engine, BanglaEngine::NotSet);
        request_download(&mut settings, BanglaLocalModel::FlexSmall);
        assert_eq!(settings.bangla_engine, BanglaEngine::OnDevice);
        assert!(switch_when_ready(
            &mut settings,
            BanglaLocalModel::FlexSmall
        ));
        assert_eq!(settings.bangla_pending_model, None);
    }

    #[test]
    fn online_keeps_working_until_the_download_is_ready() {
        let mut settings = get_default_settings();
        settings.bangla_engine = BanglaEngine::Online;
        request_download(&mut settings, BanglaLocalModel::Sravaani);
        assert_eq!(settings.bangla_engine, BanglaEngine::Online);

        assert!(switch_when_ready(&mut settings, BanglaLocalModel::Sravaani));
        assert_eq!(settings.bangla_engine, BanglaEngine::OnDevice);
        assert_eq!(settings.bangla_local_model, BanglaLocalModel::Sravaani);
    }

    #[test]
    fn a_download_nobody_waits_for_changes_nothing() {
        let mut settings = get_default_settings();
        settings.bangla_engine = BanglaEngine::Online;
        assert!(!switch_when_ready(
            &mut settings,
            BanglaLocalModel::FlexSmall
        ));
        assert_eq!(settings.bangla_engine, BanglaEngine::Online);

        // Only the last requested model is switched to.
        request_download(&mut settings, BanglaLocalModel::FlexSmall);
        request_download(&mut settings, BanglaLocalModel::FlexFull);
        assert!(!switch_when_ready(
            &mut settings,
            BanglaLocalModel::FlexSmall
        ));
        assert!(switch_when_ready(&mut settings, BanglaLocalModel::FlexFull));
    }

    #[test]
    fn download_failures_have_a_stable_reason() {
        let full = std::io::Error::from(std::io::ErrorKind::StorageFull);
        let as_text = anyhow::anyhow!("Download failed: {full:?}");
        assert_eq!(failure_reason(&full.into()), "no_space");
        assert_eq!(failure_reason(&as_text), "no_space");
        assert_eq!(
            failure_reason(&anyhow::anyhow!("Download failed: file is corrupt.")),
            "corrupt"
        );
        assert_eq!(
            failure_reason(&anyhow::anyhow!("transfer stalled")),
            "interrupted"
        );
    }
}
