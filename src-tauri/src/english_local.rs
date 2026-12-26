//! The English model on this device: its download, which goes on in the
//! background, and whether English can be used now.
//!
//! Nothing in here sends audio anywhere. A missing model is reported and never
//! replaced by an online service.

use crate::bangla_local::{failure_reason, INTERRUPTED};
use crate::bangla_transcription::BanglaSttError;
use crate::commands::models::switch_active_model;
use crate::managers::audio::AudioRecordingManager;
use crate::managers::model::{ModelManager, Transfer};
use crate::managers::transcription::TranscriptionManager;
use crate::settings::{get_settings, write_settings, AppSettings};
use log::{error, info, warn};
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

/// The model the user is waiting for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Wanted {
    Downloading {
        percentage: u8,
    },
    /// Downloaded, and about to be used.
    Ready,
    /// The download stopped halfway.
    Stopped,
}

/// Whether the chosen model can transcribe a recording made now.
pub(crate) fn check_ready(app: &AppHandle, settings: &AppSettings) -> Result<(), BanglaSttError> {
    let models = app.state::<Arc<ModelManager>>();
    let is_there = |id: &str| models.get_model_path(id).is_ok();
    let wanted = settings.english_pending_model.as_deref().map(|id| {
        if let Some(percentage) = models.download_percentage(id) {
            Wanted::Downloading { percentage }
        } else if is_there(id) {
            Wanted::Ready
        } else {
            Wanted::Stopped
        }
    });
    readiness(
        &settings.selected_model,
        is_there(&settings.selected_model),
        wanted,
    )
}

fn readiness(
    selected: &str,
    selected_is_there: bool,
    wanted: Option<Wanted>,
) -> Result<(), BanglaSttError> {
    if selected_is_there {
        return Ok(());
    }
    Err(match wanted {
        Some(Wanted::Downloading { percentage }) => {
            BanglaSttError::LocalModelDownloading { percentage }
        }
        Some(Wanted::Ready) => BanglaSttError::LocalModelDownloading { percentage: 99 },
        None if selected.is_empty() => BanglaSttError::NotSetUp,
        Some(Wanted::Stopped) | None => BanglaSttError::LocalModelMissing,
    })
}

/// Download a model in the background and use it once it is ready. Until then
/// the current one keeps working. Only the last model asked for is switched to.
pub(crate) fn start_download(app: &AppHandle, model_id: &str) {
    let mut settings = get_settings(app);
    settings.english_pending_model = Some(model_id.to_string());
    write_settings(app, settings);
    notify_settings_changed(app);

    let app = app.clone();
    let model_id = model_id.to_string();
    tauri::async_runtime::spawn(async move {
        let models = Arc::clone(&app.state::<Arc<ModelManager>>());
        // One cancelled a moment ago may still be closing its file.
        while models.transfer(&model_id) == Some(Transfer::Stopping) {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        // The user may have cancelled again meanwhile.
        if !is_wanted(&app, &model_id) {
            return;
        }
        match models.download_model(&model_id).await {
            Ok(()) => use_when_ready(&app, &model_id).await,
            Err(error) => {
                error!("Model download failed for {model_id}: {error}");
                let reason = failure_reason(&error);
                // Only a lost connection is worth continuing at the next start.
                if reason != INTERRUPTED {
                    forget_download(&app, &model_id);
                }
                let _ = app.emit(
                    "model-download-failed",
                    serde_json::json!({
                        "model_id": model_id,
                        "error": error.to_string(),
                        "reason": reason,
                    }),
                );
            }
        }
    });
}

/// Continue a download that was interrupted by quitting Kotha or by losing the
/// internet, and finish the switch if it completed just before Kotha closed.
pub(crate) fn resume_pending_download(app: &AppHandle) {
    let Some(model_id) = get_settings(app).english_pending_model else {
        return;
    };
    if app
        .state::<Arc<ModelManager>>()
        .get_model_info(&model_id)
        .is_none()
    {
        warn!("Kotha no longer offers {model_id}; not continuing its download");
        forget_download(app, &model_id);
        return;
    }
    info!("Resuming the English model download: {model_id}");
    start_download(app, &model_id);
}

/// Forget the plan to use a model. What was downloaded stays on disk.
pub(crate) fn forget_download(app: &AppHandle, model_id: &str) {
    let mut settings = get_settings(app);
    if settings.english_pending_model.as_deref() == Some(model_id) {
        settings.english_pending_model = None;
        write_settings(app, settings);
        notify_settings_changed(app);
    }
}

/// The user chose something else, so a download that is not running any more
/// must not come back at the next start and take over. A running one still
/// switches when it is done, as the English page says.
pub(crate) fn forget_stopped_download(app: &AppHandle) {
    let models = app.state::<Arc<ModelManager>>();
    let mut settings = get_settings(app);
    if drop_stopped_plan(&mut settings, |id| models.transfer(id).is_some()) {
        write_settings(app, settings);
        notify_settings_changed(app);
    }
}

fn drop_stopped_plan(settings: &mut AppSettings, is_running: impl Fn(&str) -> bool) -> bool {
    let stopped = settings
        .english_pending_model
        .as_deref()
        .is_some_and(|id| !is_running(id));
    if stopped {
        settings.english_pending_model = None;
    }
    stopped
}

/// Tell an open settings window that the backend changed what it waits for.
fn notify_settings_changed(app: &AppHandle) {
    let _ = app.emit(
        "settings-changed",
        serde_json::json!({ "setting": "english_pending_model" }),
    );
}

fn is_wanted(app: &AppHandle, model_id: &str) -> bool {
    get_settings(app).english_pending_model.as_deref() == Some(model_id)
}

async fn use_when_ready(app: &AppHandle, model_id: &str) {
    // A cancelled download also ends here, without a file.
    if app
        .state::<Arc<ModelManager>>()
        .get_model_path(model_id)
        .is_err()
    {
        return;
    }
    // Changing the model now would pull it out from under a recording.
    while app.state::<Arc<AudioRecordingManager>>().is_recording()
        || app.state::<Arc<TranscriptionManager>>().is_loading()
    {
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    if !is_wanted(app, model_id) {
        return;
    }
    let (switch_app, switch_id) = (app.clone(), model_id.to_string());
    let result =
        tauri::async_runtime::spawn_blocking(move || switch_active_model(&switch_app, &switch_id))
            .await
            .unwrap_or_else(|error| Err(error.to_string()));
    if let Err(error) = result {
        error!("Could not start using {model_id}: {error}");
    }
    forget_download(app, model_id);
}

#[cfg(test)]
mod tests {
    use super::*;
    use BanglaSttError as E;

    const MODEL: &str = "some-model";

    #[test]
    fn a_model_on_disk_works_whatever_else_downloads() {
        for wanted in [
            None,
            Some(Wanted::Stopped),
            Some(Wanted::Downloading { percentage: 10 }),
        ] {
            assert_eq!(readiness(MODEL, true, wanted), Ok(()));
        }
    }

    #[test]
    fn choosing_something_else_drops_only_a_stopped_download() {
        let mut settings = crate::settings::get_default_settings();
        assert!(!drop_stopped_plan(&mut settings, |_| false));

        settings.english_pending_model = Some(MODEL.to_string());
        assert!(!drop_stopped_plan(&mut settings, |id| id == MODEL));
        assert_eq!(settings.english_pending_model.as_deref(), Some(MODEL));

        assert!(drop_stopped_plan(&mut settings, |_| false));
        assert_eq!(settings.english_pending_model, None);
    }

    #[test]
    fn someone_who_skipped_english_is_asked_to_set_it_up() {
        assert_eq!(readiness("", false, None), Err(E::NotSetUp));
    }

    #[test]
    fn a_running_download_reports_its_progress() {
        let wanted = Some(Wanted::Downloading { percentage: 43 });
        let expected = Err(E::LocalModelDownloading { percentage: 43 });
        assert_eq!(readiness("", false, wanted), expected);
        assert_eq!(readiness(MODEL, false, wanted), expected);
    }

    #[test]
    fn a_downloaded_model_that_is_still_opening_is_not_called_missing() {
        assert_eq!(
            readiness("", false, Some(Wanted::Ready)),
            Err(E::LocalModelDownloading { percentage: 99 })
        );
    }

    #[test]
    fn a_stopped_download_or_a_deleted_file_asks_for_a_download() {
        let missing = Err(E::LocalModelMissing);
        assert_eq!(readiness("", false, Some(Wanted::Stopped)), missing);
        assert_eq!(readiness(MODEL, false, None), missing);
    }
}
