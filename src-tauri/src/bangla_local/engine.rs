//! Runs a Bangla model on this device.
//!
//! The model has its own slot, separate from `TranscriptionManager`, so
//! switching between English and Bangla never reloads either one. It follows
//! the same "unload model" setting.
//!
//! Do not log transcript text from this module.

use super::models::BanglaLocalModel;
use super::split::{is_silent, split_at_quiet_points};
use crate::bangla_transcription::{BanglaSttError, BanglaTranscript};
use crate::managers::audio::AudioRecordingManager;
use crate::managers::model::ModelManager;
use crate::managers::transcription::{resolve_gpu_device, select_transcribe_backend};
use crate::settings::{get_settings, ModelUnloadTimeout};
use log::{debug, error, info, warn};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, TryLockError};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};
use transcribe_cpp::{
    CancelToken, Error as EngineError, Model, ModelOptions, Pnc, RunOptions, Session, TimestampKind,
};

const IDLE_CHECK_INTERVAL: Duration = Duration::from_secs(10);
/// How long quitting waits for a model that is still working.
const SHUTDOWN_WAIT: Duration = Duration::from_secs(4);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BanglaScript {
    Bangla,
    EnglishLetters,
}

struct Loaded {
    model: BanglaLocalModel,
    session: Session,
}

pub(crate) struct BanglaLocalEngine {
    app: AppHandle,
    /// Held while loading and while transcribing, so nothing can unload a
    /// model in use. Never lock it on the main thread, except when quitting.
    slot: Mutex<Option<Loaded>>,
    /// Mirrors `slot` for the menu, which must not wait for it.
    loaded: AtomicBool,
    /// The accelerator settings changed since the model was loaded.
    stale: AtomicBool,
    closing: AtomicBool,
    last_used: Mutex<Instant>,
    /// Stops the transcription that is running, if there is one.
    running: Mutex<Option<CancelToken>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

impl BanglaLocalEngine {
    pub(crate) fn new(app: &AppHandle) -> Arc<Self> {
        let engine = Arc::new(Self {
            app: app.clone(),
            slot: Mutex::new(None),
            loaded: AtomicBool::new(false),
            stale: AtomicBool::new(false),
            closing: AtomicBool::new(false),
            last_used: Mutex::new(Instant::now()),
            running: Mutex::new(None),
        });
        let watcher = Arc::downgrade(&engine);
        std::thread::spawn(move || loop {
            std::thread::sleep(IDLE_CHECK_INTERVAL);
            match watcher.upgrade() {
                Some(engine) => engine.unload_if_idle(),
                None => break,
            }
        });
        engine
    }

    pub(crate) fn is_loaded(&self) -> bool {
        self.loaded.load(Ordering::Acquire)
    }

    /// Load the model in the background while the user talks, so it is ready
    /// when they stop. A failure is only logged here; `transcribe` tries again
    /// and reports it.
    pub(crate) fn preload(self: &Arc<Self>, model: BanglaLocalModel) {
        let engine = Arc::clone(self);
        std::thread::spawn(move || {
            let mut slot = lock(&engine.slot);
            if let Err(error) = engine.load(&mut slot, model) {
                warn!("Bangla model preload failed: {}", error.event_code());
            }
        });
    }

    /// Transcribe a finished recording. Blocks, so call it from a worker thread.
    pub(crate) fn transcribe(
        &self,
        model: BanglaLocalModel,
        script: BanglaScript,
        samples: &[f32],
        cancel: &CancelToken,
    ) -> Result<BanglaTranscript, BanglaSttError> {
        let result = if is_silent(samples) {
            Err(BanglaSttError::EmptyTranscript)
        } else {
            let mut slot = lock(&self.slot);
            self.load(&mut slot, model)
                .and_then(|()| self.run(&mut slot, script, samples, cancel))
        };
        self.touch();
        self.unload_if_immediate();
        result
    }

    fn run(
        &self,
        slot: &mut Option<Loaded>,
        script: BanglaScript,
        samples: &[f32],
        cancel: &CancelToken,
    ) -> Result<BanglaTranscript, BanglaSttError> {
        // Taken out of the slot while it runs: after a panic its state is
        // unknown, so it must not be used again.
        let mut loaded = slot.take().ok_or(BanglaSttError::LocalModelLoad)?;
        *lock(&self.running) = Some(cancel.clone());
        let started = Instant::now();
        let outcome = catch_unwind(AssertUnwindSafe(|| {
            run_pieces(&mut loaded, script, samples, cancel)
        }));
        *lock(&self.running) = None;

        let Ok(result) = outcome else {
            error!("The Bangla model panicked and was unloaded");
            self.set_loaded(false);
            return Err(BanglaSttError::LocalEngine);
        };
        let model = loaded.model;
        loaded.session.clear_cancel_token();
        *slot = Some(loaded);

        let text = result?;
        info!(
            "Bangla on-device transcription: model={} audio={:.1}s took={}ms characters={}",
            model.id(),
            samples.len() as f64 / 16_000.0,
            started.elapsed().as_millis(),
            text.chars().count()
        );
        BanglaTranscript::new(text)
    }

    /// Make sure `model` is in the slot.
    fn load(
        &self,
        slot: &mut Option<Loaded>,
        model: BanglaLocalModel,
    ) -> Result<(), BanglaSttError> {
        self.touch();
        let stale = self.stale.swap(false, Ordering::AcqRel);
        if !stale && slot.as_ref().is_some_and(|loaded| loaded.model == model) {
            return Ok(());
        }
        // Free the old model first, so two are never in memory together.
        *slot = None;
        self.set_loaded(false);
        if self.closing.load(Ordering::Acquire) {
            return Err(BanglaSttError::Cancelled);
        }

        let path = self
            .app
            .state::<Arc<ModelManager>>()
            .get_model_path(model.id())
            .map_err(|_| BanglaSttError::LocalModelMissing)?;
        let started = Instant::now();
        let settings = get_settings(&self.app);
        let options = ModelOptions {
            backend: select_transcribe_backend(settings.transcribe_accelerator),
            gpu_device: resolve_gpu_device(
                settings.transcribe_accelerator,
                settings.transcribe_gpu_device,
            ),
        };
        let session = Model::load_with(&path, &options)
            .and_then(|loaded| loaded.session())
            .map_err(|error| {
                error!("Failed to load Bangla model {}: {error}", model.id());
                BanglaSttError::LocalModelLoad
            })?;
        info!(
            "Loaded Bangla model {} on '{}' in {}ms",
            model.id(),
            session.model().backend(),
            started.elapsed().as_millis()
        );
        *slot = Some(Loaded { model, session });
        self.set_loaded(true);
        self.touch();
        Ok(())
    }

    /// Unload now, waiting for a running transcription to finish.
    pub(crate) fn unload(&self) {
        let mut slot = lock(&self.slot);
        if slot.take().is_some() {
            info!("Bangla model unloaded");
        }
        self.set_loaded(false);
    }

    /// Like [`Self::unload`], without making the caller wait.
    pub(crate) fn unload_in_background(self: &Arc<Self>) {
        if self.is_loaded() {
            let engine = Arc::clone(self);
            std::thread::spawn(move || engine.unload());
        }
    }

    /// Reload with the current accelerator settings before the next use.
    pub(crate) fn reload_on_next_use(&self) {
        self.stale.store(true, Ordering::Release);
    }

    fn unload_if_immediate(&self) {
        if get_settings(&self.app).model_unload_timeout == ModelUnloadTimeout::Immediately {
            self.unload();
        }
    }

    /// For a recording that ended without reaching `transcribe`. Runs in the
    /// background, because the model may still be loading for that recording.
    pub(crate) fn recording_abandoned(self: &Arc<Self>) {
        if get_settings(&self.app).model_unload_timeout == ModelUnloadTimeout::Immediately {
            let engine = Arc::clone(self);
            std::thread::spawn(move || engine.unload());
        }
    }

    fn unload_if_idle(&self) {
        if !self.is_loaded() {
            return;
        }
        let recording = self
            .app
            .try_state::<Arc<AudioRecordingManager>>()
            .is_some_and(|recorder| recorder.is_recording());
        if recording {
            self.touch();
            return;
        }
        let idle = lock(&self.last_used).elapsed();
        if !idle_too_long(get_settings(&self.app).model_unload_timeout, idle) {
            return;
        }
        // A held lock means the model is in use, so it is not idle after all.
        if let Ok(mut slot) = self.slot.try_lock() {
            *slot = None;
            self.set_loaded(false);
            info!("Bangla model unloaded after {}s idle", idle.as_secs());
        }
    }

    /// Free the model before the process exits. The Metal backend aborts the
    /// process if a model is still alive while it shuts down.
    pub(crate) fn shut_down(&self) {
        self.closing.store(true, Ordering::Release);
        if let Some(cancel) = lock(&self.running).as_ref() {
            cancel.cancel();
        }
        let deadline = Instant::now() + SHUTDOWN_WAIT;
        loop {
            match self.slot.try_lock() {
                Ok(mut slot) => {
                    *slot = None;
                    return;
                }
                Err(TryLockError::Poisoned(poisoned)) => {
                    *poisoned.into_inner() = None;
                    return;
                }
                Err(TryLockError::WouldBlock) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(20));
                }
                Err(TryLockError::WouldBlock) => {
                    warn!("Quitting while the Bangla model is still working");
                    return;
                }
            }
        }
    }

    fn touch(&self) {
        *lock(&self.last_used) = Instant::now();
    }

    fn set_loaded(&self, loaded: bool) {
        // The menu offers "Unload Model" only while something is loaded.
        if self.loaded.swap(loaded, Ordering::AcqRel) != loaded
            && !self.closing.load(Ordering::Acquire)
        {
            crate::tray::update_tray_menu(&self.app);
        }
    }
}

/// Whether the "unload model" setting says a model idle for this long should
/// go. "Immediately" is handled after each transcription instead, because here
/// it would unload the model in the middle of a recording.
fn idle_too_long(timeout: ModelUnloadTimeout, idle: Duration) -> bool {
    timeout != ModelUnloadTimeout::Immediately
        && timeout
            .to_seconds()
            .is_some_and(|limit| idle > Duration::from_secs(limit))
}

fn run_options(model: BanglaLocalModel, script: BanglaScript) -> RunOptions {
    let (pnc, language) = match model {
        // In Kotha's Flex files the punctuation switch chooses the script.
        // Without the language, Flex translates into English.
        BanglaLocalModel::FlexSmall | BanglaLocalModel::FlexFull => (
            match script {
                BanglaScript::Bangla => Pnc::Default,
                BanglaScript::EnglishLetters => Pnc::Off,
            },
            Some("bn".to_string()),
        ),
        BanglaLocalModel::Sravaani => (Pnc::Default, None),
    };
    RunOptions {
        timestamps: TimestampKind::None,
        pnc,
        language,
        ..Default::default()
    }
}

fn run_pieces(
    loaded: &mut Loaded,
    script: BanglaScript,
    samples: &[f32],
    cancel: &CancelToken,
) -> Result<String, BanglaSttError> {
    let options = run_options(loaded.model, script);
    let pieces = match loaded.model.max_piece_seconds() {
        Some(seconds) => split_at_quiet_points(samples, seconds),
        None => std::iter::once(0..samples.len()).collect(),
    };
    debug!(
        "Bangla on-device transcription in {} piece(s)",
        pieces.len()
    );

    loaded.session.set_cancel_token(cancel);
    let mut texts = Vec::with_capacity(pieces.len());
    for piece in pieces {
        if cancel.is_cancelled() {
            return Err(BanglaSttError::Cancelled);
        }
        let text = match loaded.session.run(&samples[piece], &options) {
            Ok(transcript) => transcript.text,
            Err(EngineError::Aborted { .. }) => return Err(BanglaSttError::Cancelled),
            // Most of the words are better than none.
            Err(EngineError::OutputTruncated {
                partial: Some(partial),
                ..
            }) => {
                warn!("The Bangla model reached its output limit for one piece");
                partial.text
            }
            Err(error) => {
                error!("The Bangla model failed: {error}");
                return Err(BanglaSttError::LocalEngine);
            }
        };
        texts.push(text);
    }
    if cancel.is_cancelled() {
        return Err(BanglaSttError::Cancelled);
    }
    Ok(join_pieces(&texts))
}

fn join_pieces(texts: &[String]) -> String {
    texts
        .iter()
        .flat_map(|text| text.split_whitespace())
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flex_always_gets_the_language_and_picks_the_script_with_pnc() {
        for model in [BanglaLocalModel::FlexSmall, BanglaLocalModel::FlexFull] {
            let bangla = run_options(model, BanglaScript::Bangla);
            let letters = run_options(model, BanglaScript::EnglishLetters);
            assert_eq!(bangla.pnc, Pnc::Default);
            assert_eq!(letters.pnc, Pnc::Off);
            for options in [bangla, letters] {
                assert_eq!(options.language.as_deref(), Some("bn"));
                assert_eq!(options.timestamps, TimestampKind::None);
            }
        }
    }

    #[test]
    fn sravaani_never_gets_the_flex_switch() {
        for script in [BanglaScript::Bangla, BanglaScript::EnglishLetters] {
            let options = run_options(BanglaLocalModel::Sravaani, script);
            assert_eq!(options.pnc, Pnc::Default);
            assert_eq!(options.timestamps, TimestampKind::None);
        }
    }

    #[test]
    fn idle_unloading_follows_the_setting() {
        let idle = Duration::from_secs;
        assert!(!idle_too_long(ModelUnloadTimeout::Never, idle(1_000_000)));
        assert!(!idle_too_long(ModelUnloadTimeout::Immediately, idle(60)));
        assert!(!idle_too_long(ModelUnloadTimeout::Min5, idle(299)));
        assert!(idle_too_long(ModelUnloadTimeout::Min5, idle(301)));
        assert!(idle_too_long(ModelUnloadTimeout::Sec15, idle(16)));
    }

    #[test]
    fn pieces_join_with_single_spaces() {
        let texts = [" আমি ভালো ", "", "  আছি\n", " "].map(String::from);
        assert_eq!(join_pieces(&texts), "আমি ভালো আছি");
        assert_eq!(join_pieces(&[String::new()]), "");
    }
}
