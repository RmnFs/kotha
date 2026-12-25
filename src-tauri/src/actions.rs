#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
use crate::apple_intelligence;
use crate::audio_feedback::{play_feedback_sound, play_feedback_sound_blocking, SoundType};
use crate::audio_toolkit::{is_microphone_access_denied, is_no_input_device_error, VadPolicy};
use crate::bangla_diagnostics::{self, BanglaDiagnostic, BanglaDiagnosticOutcomeCategory};
use crate::bangla_local::{BanglaLocalEngine, BanglaScript};
use crate::bangla_notice::{
    recording_start_notice, romanization_fallback_notice, romanization_setup_notice,
    stt_failure_notice, BanglaNotice, PASTE_FAILED_COPIED_NOTICE, PASTE_FAILED_NOTICE,
};
use crate::bangla_romanization::{
    romanize_bangla, PreparedRomanization, RomanizationDiagnostics, RomanizationError,
    RomanizationInput,
};
use crate::bangla_route::{self, BanglaRoute};
use crate::bangla_transcription::{
    check_stt_setup, BanglaStreamingManager, BanglaSttError, CancellationContext, RecordedAudio,
};
use crate::english_online;
use crate::managers::audio::AudioRecordingManager;
use crate::managers::history::HistoryManager;
use crate::managers::model::ModelManager;
use crate::managers::transcription::StreamWorkKind;
use crate::managers::transcription::TranscriptionManager;
use crate::settings::{
    get_settings, AppSettings, EnglishEngine, OverlayStyle, APPLE_INTELLIGENCE_PROVIDER_ID,
};
use crate::shortcut;
use crate::speech_language::SpeechLanguage;
use crate::transcription_mode::{
    TranscriptionMode, TRANSCRIBE_BANGLA_ROMANIZED_BINDING_ID, TRANSCRIBE_BINDING_ID,
    TRANSCRIBE_WITH_POST_PROCESS_BINDING_ID,
};
use crate::tray::{change_tray_icon, TrayIconState};
use crate::utils::{
    self, show_limit_reached_overlay, show_processing_overlay, show_recording_overlay,
    show_romanizing_overlay, show_transcribing_overlay,
};
use crate::TranscriptionCoordinator;
use ferrous_opencc::{config::BuiltinConfig, OpenCC};
use log::{debug, error, warn};
use once_cell::sync::Lazy;
use std::collections::HashMap;
use std::future::Future;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::Manager;
use tauri::{AppHandle, Emitter};

/// Bumped each time a recording takes over the tray and overlay. A paste still
/// finishing for an earlier recording compares against it, so its cleanup does
/// not hide the new recording's overlay or reset its tray icon.
static RECORDING_SESSION: AtomicU64 = AtomicU64::new(0);

const CANCELLATION_POLL_INTERVAL: Duration = Duration::from_millis(25);

/// The Bangla route has one active recording at a time (enforced by the
/// coordinator). Keep the in-flight STT identity selected at hotkey press so
/// a settings edit during capture cannot make a streaming diagnostic report a
/// model that the WebSocket did not actually use. This is cleared at the
/// terminal path and is separate from the latest diagnostic snapshot.
struct BanglaRecordingStart {
    session_id: u64,
    binding_id: String,
    started_at: Instant,
    /// Fixed for the whole recording, so audio never goes somewhere the user
    /// had not chosen when they started talking.
    route: BanglaRoute,
    stt_provider: String,
    stt_model: String,
    streaming: bool,
    /// Dropping this, as a cancelled recording does, closes the connection.
    prepared_romanization: Option<PreparedRomanization>,
}

static BANGLA_RECORDING_START: Lazy<Mutex<Option<BanglaRecordingStart>>> =
    Lazy::new(|| Mutex::new(None));

/// The active English recording. Its ID keeps the time limit of an earlier,
/// already finished recording from stopping this one.
struct EnglishRecordingStart {
    session_id: u64,
    binding_id: String,
    /// The settings an online recording started with, or `None` on this device.
    /// Changing a setting while talking never sends the recording elsewhere.
    online: Option<AppSettings>,
}

static ENGLISH_RECORDING_START: Mutex<Option<EnglishRecordingStart>> = Mutex::new(None);

static NEXT_RECORDING_SESSION_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StopReason {
    HotkeyRelease,
    LimitReached,
}

impl StopReason {
    fn diagnostic_value(self) -> &'static str {
        match self {
            Self::HotkeyRelease => "hotkey_release",
            Self::LimitReached => "limit_reached",
        }
    }
}

#[derive(Clone, serde::Serialize)]
struct RecordingErrorEvent {
    error_type: String,
    detail: Option<String>,
}

#[derive(Clone, serde::Serialize)]
struct TranscriptionErrorEvent {
    error_type: String,
    /// Which service failed, so the message can name it.
    provider: String,
    /// Progress of the model download the user has to wait for.
    percentage: Option<u8>,
}

#[derive(Clone, serde::Serialize)]
struct BanglaRomanizationErrorEvent {
    error_type: String,
}

/// Privacy-safe latency breakdown for one Bangla operation. All times are
/// local durations; this deliberately contains no transcript, audio, key,
/// endpoint, or provider-response data.
#[derive(Clone)]
struct BanglaLatency {
    enabled: bool,
    romanization_enabled: bool,
    stt_provider: String,
    stt_model: String,
    stt_transport: String,
    romanization_provider: Option<String>,
    romanization_model: Option<String>,
    recording_started_at: Option<Instant>,
    recording_stop_reason: String,
    post_stop_started_at: Instant,
    audio_duration_ms: u128,
    recorder_stop_ms: u128,
    stt_finalize_ms: Option<u128>,
    stt_ms: u128,
    romanization_ms: u128,
    romanization_diagnostics: RomanizationDiagnostics,
    error_code: Option<String>,
    fallback_reason: Option<String>,
}

impl BanglaLatency {
    fn new(
        enabled: bool,
        settings: &AppSettings,
        route: BanglaRoute,
        recording_started_at: Option<Instant>,
        post_stop_started_at: Instant,
    ) -> Self {
        let romanization_enabled = route.romanizes_online(settings);
        let romanization_provider =
            romanization_enabled.then(|| settings.bangla_romanization_provider_id.clone());
        let romanization_model = romanization_enabled.then(|| {
            settings
                .bangla_romanization_models
                .get(&settings.bangla_romanization_provider_id)
                .cloned()
                .unwrap_or_default()
        });
        Self {
            enabled,
            romanization_enabled,
            stt_provider: route.provider_id(settings),
            stt_model: route.model_id(settings),
            stt_transport: if route.streams(settings) {
                "streaming".to_string()
            } else {
                route.transport().to_string()
            },
            romanization_provider,
            romanization_model,
            recording_started_at,
            recording_stop_reason: "not_started".to_string(),
            post_stop_started_at,
            audio_duration_ms: 0,
            recorder_stop_ms: 0,
            stt_finalize_ms: None,
            stt_ms: 0,
            romanization_ms: 0,
            romanization_diagnostics: RomanizationDiagnostics::default(),
            error_code: None,
            fallback_reason: None,
        }
    }

    fn set_error(&mut self, error_code: &str) {
        self.error_code = Some(error_code.to_string());
    }

    fn set_romanization_diagnostics(&mut self, diagnostics: RomanizationDiagnostics) {
        self.romanization_diagnostics = diagnostics;
    }

    fn finish(self, app: &AppHandle, outcome: &str, paste_queue_ms: u128, paste_call_ms: u128) {
        if !self.enabled {
            return;
        }

        let recording_to_terminal_ms = self
            .recording_started_at
            .map(|started| started.elapsed().as_millis())
            .unwrap_or(0);
        let post_stop_total_ms = self.post_stop_started_at.elapsed().as_millis();
        let outcome_category = bangla_outcome_category(outcome);
        let error_code = self.error_code.or_else(|| {
            matches!(outcome_category, BanglaDiagnosticOutcomeCategory::Failed)
                .then(|| outcome.to_string())
        });

        debug!(
            "bangla_latency outcome={} stt_provider={} stt_model={} stt_transport={} romanization_enabled={} romanization_provider={} romanization_model={} recording_stop_reason={} recording_to_terminal_ms={} post_stop_total_ms={} audio_duration_ms={} recorder_stop_ms={} stt_finalize_ms={} stt_ms={} romanization_ms={} romanization_transport={} romanization_headers_ms={} romanization_body_ms={} paste_queue_ms={} paste_call_ms={}",
            outcome,
            self.stt_provider,
            self.stt_model,
            self.stt_transport,
            self.romanization_enabled,
            self.romanization_provider.as_deref().unwrap_or("disabled"),
            self.romanization_model.as_deref().unwrap_or("disabled"),
            self.recording_stop_reason,
            recording_to_terminal_ms,
            post_stop_total_ms,
            self.audio_duration_ms,
            self.recorder_stop_ms,
            self.stt_finalize_ms.unwrap_or(0),
            self.stt_ms,
            self.romanization_ms,
            if self.romanization_diagnostics.used_prepared_connection {
                "prepared"
            } else {
                "request"
            },
            self.romanization_diagnostics
                .request_headers_ms
                .unwrap_or(0),
            self.romanization_diagnostics
                .response_body_ms
                .unwrap_or(0),
            paste_queue_ms,
            paste_call_ms,
        );

        bangla_diagnostics::publish(
            app,
            BanglaDiagnostic {
                outcome: outcome.to_string(),
                outcome_category,
                error_code,
                fallback_reason: self.fallback_reason,
                stt_provider: self.stt_provider,
                stt_model: self.stt_model,
                stt_transport: self.stt_transport,
                romanization_enabled: self.romanization_enabled,
                romanization_provider: self.romanization_provider,
                romanization_model: self.romanization_model,
                recording_stop_reason: self.recording_stop_reason,
                recording_duration_ms: millis_u64(self.audio_duration_ms),
                recorder_stop_ms: millis_u64(self.recorder_stop_ms),
                stt_finalize_ms: self.stt_finalize_ms.map(millis_u64),
                stt_ms: millis_u64(self.stt_ms),
                romanization_ms: millis_u64(self.romanization_ms),
                romanization_headers_ms: self.romanization_diagnostics.request_headers_ms,
                romanization_body_ms: self.romanization_diagnostics.response_body_ms,
                provider_queue_ms: self.romanization_diagnostics.provider_queue_ms,
                provider_prompt_ms: self.romanization_diagnostics.provider_prompt_ms,
                provider_completion_ms: self.romanization_diagnostics.provider_completion_ms,
                provider_total_ms: self.romanization_diagnostics.provider_total_ms,
                provider_prompt_tokens: self.romanization_diagnostics.provider_prompt_tokens,
                provider_output_tokens: self.romanization_diagnostics.provider_output_tokens,
                provider_thinking_tokens: self.romanization_diagnostics.provider_thinking_tokens,
                provider_request_id: self.romanization_diagnostics.request_id,
                paste_queue_ms: millis_u64(paste_queue_ms),
                paste_call_ms: millis_u64(paste_call_ms),
                post_stop_total_ms: millis_u64(post_stop_total_ms),
                recording_to_terminal_ms: millis_u64(recording_to_terminal_ms),
            },
        );
    }
}

fn millis_u64(milliseconds: u128) -> u64 {
    u64::try_from(milliseconds).unwrap_or(u64::MAX)
}

fn bangla_outcome_category(outcome: &str) -> BanglaDiagnosticOutcomeCategory {
    match outcome {
        "pasted_romanized" => BanglaDiagnosticOutcomeCategory::Romanized,
        "pasted_raw" => BanglaDiagnosticOutcomeCategory::RawBangla,
        outcome if outcome.starts_with("pasted_raw_after_romanization") => {
            BanglaDiagnosticOutcomeCategory::RomanizationFallback
        }
        outcome if outcome.starts_with("cancelled") => BanglaDiagnosticOutcomeCategory::Cancelled,
        _ => BanglaDiagnosticOutcomeCategory::Failed,
    }
}

/// Drop guard that notifies the [`TranscriptionCoordinator`] when the
/// transcription pipeline finishes — whether it completes normally or panics.
struct FinishGuard(AppHandle);
impl Drop for FinishGuard {
    fn drop(&mut self) {
        if let Some(c) = self.0.try_state::<TranscriptionCoordinator>() {
            c.notify_processing_finished();
        }
        // The pipeline just freed its large transient buffers (captured PCM,
        // WAV copy, engine scratch); hand the cached pages back to the OS so
        // they don't sit in malloc arenas until they get swapped out (#1792).
        crate::memory::trim_freed_memory();
    }
}

/// Gives the cancel shortcut (Escape) back to other apps when dropped. Kept
/// until the text is ready for Bangla and online English, because that can take
/// a while.
/// Declare it after [`FinishGuard`], so it is dropped before the next recording
/// can start and ask for the shortcut again.
struct CancelShortcutGuard(AppHandle);
impl Drop for CancelShortcutGuard {
    fn drop(&mut self) {
        shortcut::unregister_cancel_shortcut(&self.0);
    }
}

// Shortcut Action Trait
pub trait ShortcutAction: Send + Sync {
    fn start(&self, app: &AppHandle, binding_id: &str, shortcut_str: &str);
    fn stop(&self, app: &AppHandle, binding_id: &str, shortcut_str: &str);
}

// Transcription action. The binding-selected mode is fixed for the action's
// lifetime, so its start and stop paths cannot disagree about the route.
struct TranscribeAction {
    mode: TranscriptionMode,
}

/// Field name for structured output JSON schema
const TRANSCRIPTION_FIELD: &str = "transcription";

/// Strip invisible Unicode characters that some LLMs may insert
fn strip_invisible_chars(s: &str) -> String {
    s.replace(['\u{200B}', '\u{200C}', '\u{200D}', '\u{FEFF}'], "")
}

/// Strip a leading `<think>...</think>` block. Some endpoints can't disable
/// reasoning, and some local servers put the reasoning text into `content`
/// instead of a separate field — without this the user would get the model's
/// chain of thought pasted along with the cleaned transcription.
fn strip_think_block(s: &str) -> &str {
    if let Some(rest) = s.trim_start().strip_prefix("<think>") {
        if let Some(end) = rest.find("</think>") {
            return rest[end + "</think>".len()..].trim_start();
        }
    }
    s
}

/// Build a system prompt from the user's prompt template.
/// Removes `${output}` placeholder since the transcription is sent as the user message.
fn build_system_prompt(prompt_template: &str) -> String {
    prompt_template.replace("${output}", "").trim().to_string()
}

/// Returns `true` when a transcription has no meaningful content to
/// post-process (empty or whitespace-only). Used to skip the post-processing
/// LLM call when nothing was actually transcribed, which would otherwise make
/// the model reply with an error message such as "you need to provide the
/// transcription".
fn is_blank_transcription(transcription: &str) -> bool {
    transcription.trim().is_empty()
}

async fn complete_unless_cancelled<F, C>(operation: F, is_cancelled: C) -> Option<F::Output>
where
    F: Future,
    C: Fn() -> bool,
{
    tokio::pin!(operation);

    loop {
        if is_cancelled() {
            return None;
        }

        if let Ok(result) =
            tokio::time::timeout(CANCELLATION_POLL_INTERVAL, operation.as_mut()).await
        {
            return Some(result);
        }
    }
}

/// Unloads the on-device Bangla model when a recording ends, if the "unload
/// model" setting says to do so immediately. Covers every way out, including
/// recordings that never reach the model.
struct BanglaModelGuard(AppHandle);

impl Drop for BanglaModelGuard {
    fn drop(&mut self) {
        self.0
            .state::<Arc<BanglaLocalEngine>>()
            .recording_abandoned();
    }
}

/// Bangla capture shares the ordinary recorder/VAD lifecycle and never touches
/// the English model. `BanglaRoute` decides whether the recording is
/// transcribed on this device or online. Online, the persisted mode decides
/// whether Deepgram receives the recorder frames during capture or a completed
/// WAV after release.
fn start_bangla_recording(app: &AppHandle, binding_id: &str) {
    let start_time = Instant::now();
    debug!(
        "Bangla transcription start called for binding: {}",
        binding_id
    );

    let settings = get_settings(app);
    // Nothing can be transcribed without this, so say why now instead of
    // after up to two minutes of talking.
    let route = match bangla_route::ready_route(app, &settings) {
        Ok(route) => route,
        Err(error) => {
            let route = BanglaRoute::chosen(&settings).unwrap_or(BanglaRoute::Online);
            report_stt_failure(app, error, &route.provider_id(&settings));
            let mut latency =
                BanglaLatency::new(settings.debug_mode, &settings, route, None, Instant::now());
            latency.set_error(error.event_code());
            latency.finish(app, "setup_incomplete", 0, 0);
            return;
        }
    };
    let local_engine = app.state::<Arc<BanglaLocalEngine>>();
    if let BanglaRoute::OnDevice(model) = route {
        // Loading takes about a second, so do it while the user talks.
        local_engine.preload(model);
    }

    let rm = app.state::<Arc<AudioRecordingManager>>();

    // VAD remains useful for the shared capture path. Unlike the local action,
    // this branch does not touch TranscriptionManager or a local streaming
    // session.
    let rm_clone = Arc::clone(&rm);
    std::thread::spawn(move || {
        if let Err(e) = rm_clone.preload_vad() {
            debug!("Bangla VAD pre-load failed: {}", e);
        }
    });

    RECORDING_SESSION.fetch_add(1, Ordering::SeqCst);
    change_tray_icon(app, TrayIconState::Recording);

    // Clear a timestamp from a cancelled or failed previous attempt before
    // this recording has a chance to become active.
    *BANGLA_RECORDING_START.lock().unwrap() = None;
    let bangla_streaming = app.state::<Arc<BanglaStreamingManager>>();
    let use_streaming = route.streams(&settings);
    if use_streaming {
        // Open the bounded route before capture begins. Frames can queue while
        // the WebSocket handshake completes without blocking the recorder.
        bangla_streaming.start(&settings, SpeechLanguage::Bangla);
    } else {
        bangla_streaming.cancel_active();
    }
    let is_always_on = settings.always_on_microphone;
    let vad_policy = if !settings.vad_enabled {
        VadPolicy::Disabled
    } else if use_streaming {
        VadPolicy::Streaming
    } else {
        VadPolicy::Offline
    };

    // Bangla does not expose provider partials in this checkpoint, so both
    // cloud modes use the existing compact recording overlay. Without a working
    // LLM setup the recording is still useful, but say first that it will
    // paste plain Bangla.
    match route.check_romanization(&settings) {
        Ok(()) => show_recording_overlay(app, SpeechLanguage::Bangla),
        Err(error) => {
            let flex_would_help = matches!(
                route,
                BanglaRoute::OnDevice(model) if !model.writes_english_letters()
            );
            let notice = romanization_setup_notice(error, flex_would_help);
            utils::show_notice_then_recording_overlay(
                app,
                notice.kind,
                notice.message_key,
                notice.duration,
                SpeechLanguage::Bangla,
            );
            utils::set_bangla_setup_warning(app, true);
        }
    }

    // Start the wall-clock safety budget before asking the recorder to begin.
    // This guarantees microphone/setup latency cannot extend cloud capture
    // beyond the product limit.
    let recording_started_at = Instant::now();
    let mut recording_error: Option<String> = None;
    if is_always_on {
        let rm_clone = Arc::clone(&rm);
        let app_clone = app.clone();
        std::thread::spawn(move || {
            play_feedback_sound_blocking(&app_clone, SoundType::Start);
            rm_clone.apply_mute();
        });

        if let Err(e) = rm.try_start_recording(binding_id, vad_policy) {
            debug!("Bangla recording failed: {}", e);
            recording_error = Some(e);
        }
    } else {
        match rm.try_start_recording(binding_id, vad_policy) {
            Ok(()) => {
                let app_clone = app.clone();
                let rm_clone = Arc::clone(&rm);
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_millis(100));
                    play_feedback_sound_blocking(&app_clone, SoundType::Start);
                    rm_clone.apply_mute();
                });
            }
            Err(e) => {
                debug!("Bangla recording failed: {}", e);
                recording_error = Some(e);
            }
        }
    }

    if recording_error.is_none() {
        let session_id = NEXT_RECORDING_SESSION_ID.fetch_add(1, Ordering::Relaxed);
        *BANGLA_RECORDING_START.lock().unwrap() = Some(BanglaRecordingStart {
            session_id,
            binding_id: binding_id.to_string(),
            started_at: recording_started_at,
            route,
            stt_provider: route.provider_id(&settings),
            stt_model: route.model_id(&settings),
            streaming: use_streaming,
            prepared_romanization: route
                .romanizes_online(&settings)
                .then(|| PreparedRomanization::start(&settings))
                .flatten(),
        });
        shortcut::register_cancel_shortcut(app);

        stop_at_deadline(
            app,
            binding_id,
            session_id,
            recording_started_at + SpeechLanguage::Bangla.max_recording(),
            settings.push_to_talk,
        );
    } else {
        bangla_streaming.cancel_active();
        local_engine.recording_abandoned();
        change_tray_icon(app, TrayIconState::Idle);
        if let Some(err) = recording_error {
            let error_type = if is_microphone_access_denied(&err) {
                "microphone_permission_denied"
            } else if is_no_input_device_error(&err) {
                "no_input_device"
            } else {
                "unknown"
            };
            show_bangla_notice(app, recording_start_notice(error_type));
            let mut latency =
                BanglaLatency::new(settings.debug_mode, &settings, route, None, Instant::now());
            latency.set_error(error_type);
            latency.finish(app, "recording_start_failed", 0, 0);
            let _ = app.emit(
                "recording-error",
                RecordingErrorEvent {
                    error_type: error_type.to_string(),
                    detail: Some(err),
                },
            );
        }
    }

    debug!(
        "Bangla transcription start completed in {:?} (transport={})",
        start_time.elapsed(),
        if use_streaming {
            "streaming"
        } else {
            route.transport()
        }
    );
}

/// Complete the diagnostic for Escape/cancel while a Bangla recording is
/// still active. Once release processing starts, `stop_bangla_recording` owns
/// the timestamp and records cancellation at the stage where it occurred.
pub(crate) fn finish_cancelled_bangla_recording(app: &AppHandle) {
    let Some(recording_start) = BANGLA_RECORDING_START.lock().unwrap().take() else {
        return;
    };
    app.state::<Arc<BanglaLocalEngine>>().recording_abandoned();
    let settings = get_settings(app);
    let mut latency = BanglaLatency::new(
        settings.debug_mode,
        &settings,
        recording_start.route,
        Some(recording_start.started_at),
        Instant::now(),
    );
    latency.stt_provider = recording_start.stt_provider;
    latency.stt_model = recording_start.stt_model;
    latency.stt_transport = if recording_start.streaming {
        "streaming".to_string()
    } else {
        recording_start.route.transport().to_string()
    };
    latency.recording_stop_reason = "cancelled".to_string();
    latency.audio_duration_ms = recording_start.started_at.elapsed().as_millis();
    latency.set_error("cancelled");
    latency.finish(app, "cancelled_while_recording", 0, 0);
}

/// Claim the active English recording, so only one stop can act on it.
fn take_english_recording_start(
    binding_id: &str,
    expected_session_id: Option<u64>,
) -> Option<EnglishRecordingStart> {
    ENGLISH_RECORDING_START
        .lock()
        .unwrap()
        .take_if(|recording| {
            recording.binding_id == binding_id
                && expected_session_id.is_none_or(|id| id == recording.session_id)
        })
}

fn take_bangla_recording_start(
    binding_id: &str,
    expected_session_id: Option<u64>,
) -> Option<BanglaRecordingStart> {
    let mut active = BANGLA_RECORDING_START.lock().unwrap();
    let matches = active.as_ref().is_some_and(|recording| {
        bangla_recording_matches(recording, binding_id, expected_session_id)
    });
    matches.then(|| active.take()).flatten()
}

fn bangla_recording_matches(
    recording: &BanglaRecordingStart,
    binding_id: &str,
    expected_session_id: Option<u64>,
) -> bool {
    recording.binding_id == binding_id
        && match expected_session_id {
            Some(session_id) => recording.session_id == session_id,
            None => true,
        }
}

fn stop_bangla_recording(
    app: &AppHandle,
    binding_id: &str,
    stop_reason: StopReason,
    expected_session_id: Option<u64>,
) -> bool {
    // Hotkey release, the safety deadline, and cancellation can race. Only the
    // first caller that claims this exact recording may change UI state or run
    // the transcription pipeline.
    let Some(recording_start) = take_bangla_recording_start(binding_id, expected_session_id) else {
        debug!(
            "Ignoring duplicate or stale Bangla stop for binding: {}",
            binding_id
        );
        return false;
    };

    let post_stop_started_at = Instant::now();
    let cancel_shortcut = CancelShortcutGuard(app.clone());

    debug!(
        "Bangla transcription stop called for binding: {} (reason={})",
        binding_id,
        stop_reason.diagnostic_value()
    );

    if stop_reason == StopReason::LimitReached {
        let _ = app.emit("bangla-recording-limit-reached", ());
    }

    let ah = app.clone();
    let rm = Arc::clone(&app.state::<Arc<AudioRecordingManager>>());
    let bangla_streaming = Arc::clone(&app.state::<Arc<BanglaStreamingManager>>());

    // Keep the normal working state visible while transcription finishes.
    change_tray_icon(app, TrayIconState::Transcribing);
    if stop_reason == StopReason::LimitReached {
        // The user did not stop this recording, so say why it ended.
        show_limit_reached_overlay(app);
    } else {
        show_transcribing_overlay(app);
    }
    rm.remove_mute();
    play_feedback_sound(app, SoundType::Stop);

    let binding_id = binding_id.to_string();
    let cancel_generation = rm.cancel_generation();
    let settings = get_settings(app);
    let recording_started_at = Some(recording_start.started_at);
    let route = recording_start.route;

    tauri::async_runtime::spawn(async move {
        let _guard = FinishGuard(ah.clone());
        let _model_guard = BanglaModelGuard(ah.clone());
        let _cancel_shortcut = cancel_shortcut;
        let mut latency = BanglaLatency::new(
            settings.debug_mode,
            &settings,
            route,
            recording_started_at,
            post_stop_started_at,
        );
        latency.recording_stop_reason = stop_reason.diagnostic_value().to_string();
        if recording_start.streaming {
            latency.stt_provider = recording_start.stt_provider.clone();
            latency.stt_model = recording_start.stt_model.clone();
            latency.stt_transport = "streaming".to_string();
        }

        let recorder_stop_started_at = Instant::now();
        let samples = if stop_reason == StopReason::LimitReached {
            rm.stop_recording_without_buffer(&binding_id, cancel_generation)
        } else {
            rm.stop_recording(&binding_id, cancel_generation)
        };
        let Some(mut samples) = samples else {
            debug!("Bangla recording ended without samples");
            latency.recorder_stop_ms = recorder_stop_started_at.elapsed().as_millis();
            latency.set_error("empty_audio");
            latency.finish(&ah, "no_audio", 0, 0);
            bangla_streaming.cancel_active();
            utils::hide_recording_overlay(&ah);
            change_tray_icon(&ah, TrayIconState::Idle);
            return;
        };
        // Scheduling, the recorder drain, and the trailing buffer can push a
        // recording slightly past the limit, however it was stopped. Preserve
        // the first two minutes rather than rejecting the entire recording.
        samples.truncate(SpeechLanguage::Bangla.max_samples());
        latency.recorder_stop_ms = recorder_stop_started_at.elapsed().as_millis();
        // The Bangla recorder is always 16 kHz mono. This duration is useful
        // context for comparing stage latency across recordings.
        latency.audio_duration_ms = samples.len() as u128 * 1_000 / 16_000;

        if rm.was_cancelled_since(cancel_generation) {
            debug!("Bangla recording was cancelled after capture closed");
            latency.set_error("cancelled");
            latency.finish(&ah, "cancelled_after_capture", 0, 0);
            bangla_streaming.cancel_active();
            utils::hide_recording_overlay(&ah);
            change_tray_icon(&ah, TrayIconState::Idle);
            return;
        }

        let history_samples = samples.clone();
        let audio = match RecordedAudio::from_recorder(samples, SpeechLanguage::Bangla) {
            Ok(audio) => audio,
            Err(error) => {
                bangla_streaming.cancel_active();
                report_stt_failure(&ah, error, &latency.stt_provider);
                latency.set_error(error.event_code());
                latency.finish(&ah, "invalid_audio", 0, 0);
                change_tray_icon(&ah, TrayIconState::Idle);
                return;
            }
        };
        let rm_for_cancel = Arc::clone(&rm);
        let cancellation =
            CancellationContext::new(move || rm_for_cancel.was_cancelled_since(cancel_generation));
        let stt_started_at = Instant::now();

        // Stopping the recorder drains its resampler and invokes the audio
        // callback for the final frames before returning. The streaming
        // manager therefore queues CloseStream strictly after all captured
        // audio. Batch mode and on-device recordings return `None` here.
        let streaming_finalize_started_at = Instant::now();
        let Some(streaming_result) = complete_unless_cancelled(bangla_streaming.finish(), || {
            rm.was_cancelled_since(cancel_generation)
        })
        .await
        else {
            debug!("Bangla streaming finalization cancelled");
            bangla_streaming.cancel_active();
            latency.stt_ms = stt_started_at.elapsed().as_millis();
            if recording_start.streaming {
                latency.stt_finalize_ms = Some(streaming_finalize_started_at.elapsed().as_millis());
            }
            latency.set_error("cancelled");
            latency.finish(&ah, "cancelled_during_stt", 0, 0);
            utils::hide_recording_overlay(&ah);
            change_tray_icon(&ah, TrayIconState::Idle);
            return;
        };
        if streaming_result.is_some() {
            latency.stt_finalize_ms = Some(streaming_finalize_started_at.elapsed().as_millis());
        }
        let (result, transport) = match streaming_result {
            Some(Ok(transcript)) => {
                debug!("Bangla streaming transcription finalized");
                (Ok(transcript), "streaming")
            }
            Some(Err(failure)) if !failure.fallback_allowed => (Err(failure.error), "streaming"),
            Some(Err(failure)) => {
                // The final transcript will come from the batch request made
                // with the release-time settings, not the failed live stream.
                latency.stt_provider = settings.bangla_stt_provider_id.clone();
                latency.stt_model = settings
                    .bangla_stt_models
                    .get(&settings.bangla_stt_provider_id)
                    .cloned()
                    .unwrap_or_default();
                latency.fallback_reason = Some(failure.error.event_code().to_string());
                debug!(
                    "Bangla streaming failed with {}; using one batch fallback",
                    failure.error.event_code()
                );
                let Some(batch_result) = complete_unless_cancelled(
                    bangla_route::transcribe(&ah, route, audio, &settings, cancellation.clone()),
                    || rm.was_cancelled_since(cancel_generation),
                )
                .await
                else {
                    debug!("Bangla batch fallback cancelled");
                    latency.stt_ms = stt_started_at.elapsed().as_millis();
                    latency.stt_transport = "streaming_batch_fallback".to_string();
                    latency.set_error("cancelled");
                    latency.finish(&ah, "cancelled_during_stt", 0, 0);
                    utils::hide_recording_overlay(&ah);
                    change_tray_icon(&ah, TrayIconState::Idle);
                    return;
                };
                (batch_result, "streaming_batch_fallback")
            }
            None => {
                // The complete recording is transcribed on this device, or
                // uploaded only now that it has stopped.
                let Some(batch_result) = complete_unless_cancelled(
                    bangla_route::transcribe(&ah, route, audio, &settings, cancellation.clone()),
                    || rm.was_cancelled_since(cancel_generation),
                )
                .await
                else {
                    debug!("Bangla transcription cancelled");
                    latency.stt_ms = stt_started_at.elapsed().as_millis();
                    latency.set_error("cancelled");
                    latency.finish(&ah, "cancelled_during_stt", 0, 0);
                    utils::hide_recording_overlay(&ah);
                    change_tray_icon(&ah, TrayIconState::Idle);
                    return;
                };
                (batch_result, route.transport())
            }
        };
        latency.stt_ms = stt_started_at.elapsed().as_millis();
        latency.stt_transport = transport.to_string();

        match result {
            Ok(transcript) if !rm.was_cancelled_since(cancel_generation) => {
                let raw_bangla = transcript.text;

                // Without an online Romanization stage, the transcript is
                // already in its final script. It uses the same
                // cancellation-safe paste and is not sent to any provider.
                if !route.romanizes_online(&settings) {
                    let outcome = match route.transcript_script(&settings) {
                        BanglaScript::Bangla => "pasted_raw",
                        BanglaScript::EnglishLetters => "pasted_romanized",
                    };
                    save_bangla_history(&ah, history_samples, raw_bangla.clone());
                    schedule_bangla_paste(
                        &ah,
                        Arc::clone(&rm),
                        cancel_generation,
                        raw_bangla,
                        latency,
                        outcome,
                        None,
                    );
                    return;
                }

                // Romanization is an optional stage of the Bangla route. The
                // explicit fallback below is a product decision: only a
                // verified STT transcript can be pasted when its Romanization
                // provider fails.
                show_romanizing_overlay(&ah);
                let input = match RomanizationInput::new(raw_bangla.clone()) {
                    Ok(input) => input,
                    Err(error) => {
                        emit_bangla_romanization_error(&ah, error);
                        latency.set_error(error.event_code());
                        save_bangla_history(&ah, history_samples, raw_bangla.clone());
                        schedule_bangla_paste(
                            &ah,
                            Arc::clone(&rm),
                            cancel_generation,
                            raw_bangla,
                            latency,
                            "pasted_raw_after_romanization_input_error",
                            romanization_fallback_notice(error),
                        );
                        return;
                    }
                };
                let romanization_started_at = Instant::now();
                let Some(romanization) = complete_unless_cancelled(
                    romanize_bangla(
                        input,
                        &settings,
                        cancellation,
                        recording_start.prepared_romanization,
                    ),
                    || rm.was_cancelled_since(cancel_generation),
                )
                .await
                else {
                    debug!("Bangla Romanization request cancelled");
                    latency.romanization_ms = romanization_started_at.elapsed().as_millis();
                    latency.set_error("cancelled");
                    latency.finish(&ah, "cancelled_during_romanization", 0, 0);
                    utils::hide_recording_overlay(&ah);
                    change_tray_icon(&ah, TrayIconState::Idle);
                    return;
                };
                latency.romanization_ms = romanization_started_at.elapsed().as_millis();
                latency.set_romanization_diagnostics(romanization.diagnostics);

                match romanization.result {
                    Ok(result) if !rm.was_cancelled_since(cancel_generation) => {
                        save_bangla_history(&ah, history_samples, result.romanized_text.clone());
                        schedule_bangla_paste(
                            &ah,
                            Arc::clone(&rm),
                            cancel_generation,
                            result.romanized_text,
                            latency,
                            "pasted_romanized",
                            None,
                        );
                    }
                    Ok(_) | Err(RomanizationError::Cancelled) => {
                        debug!("Bangla Romanization result suppressed after cancellation");
                        latency.set_error("cancelled");
                        latency.finish(&ah, "cancelled_after_romanization", 0, 0);
                        utils::hide_recording_overlay(&ah);
                        change_tray_icon(&ah, TrayIconState::Idle);
                    }
                    Err(error) => {
                        emit_bangla_romanization_error(&ah, error);
                        latency.set_error(error.event_code());
                        save_bangla_history(&ah, history_samples, raw_bangla.clone());
                        schedule_bangla_paste(
                            &ah,
                            Arc::clone(&rm),
                            cancel_generation,
                            raw_bangla,
                            latency,
                            "pasted_raw_after_romanization_error",
                            romanization_fallback_notice(error),
                        );
                    }
                }
            }
            Ok(_) | Err(BanglaSttError::Cancelled) => {
                debug!("Bangla result suppressed after cancellation");
                latency.set_error("cancelled");
                latency.finish(&ah, "cancelled_after_stt", 0, 0);
                utils::hide_recording_overlay(&ah);
                change_tray_icon(&ah, TrayIconState::Idle);
            }
            Err(error) => {
                report_stt_failure(&ah, error, &latency.stt_provider);
                latency.set_error(error.event_code());
                latency.finish(&ah, "stt_failed", 0, 0);
                // Keep the audio so it can be retried, even if no words were
                // heard: the user may have said something that was missed.
                save_bangla_history(&ah, history_samples, String::new());
                change_tray_icon(&ah, TrayIconState::Idle);
            }
        }
    });
    true
}

/// Stop a recording at `deadline` if it is still running by then. Goes through
/// the coordinator, so it cannot race with a key press.
fn stop_at_deadline(
    app: &AppHandle,
    binding_id: &str,
    session_id: u64,
    deadline: Instant,
    push_to_talk: bool,
) {
    let app = app.clone();
    let binding_id = binding_id.to_string();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(deadline.saturating_duration_since(Instant::now())).await;
        if let Some(coordinator) = app.try_state::<TranscriptionCoordinator>() {
            coordinator.request_limit_stop(&binding_id, session_id, push_to_talk);
        } else {
            stop_recording_at_limit(&app, &binding_id, session_id);
        }
    });
}

/// Called only by the serialized transcription coordinator when the
/// session-scoped safety deadline expires. Returns false if that recording has
/// already ended.
pub(crate) fn stop_recording_at_limit(app: &AppHandle, binding_id: &str, session_id: u64) -> bool {
    let reason = StopReason::LimitReached;
    match TranscriptionMode::from_binding_id(binding_id) {
        Some(TranscriptionMode::BanglaRomanization) => {
            stop_bangla_recording(app, binding_id, reason, Some(session_id))
        }
        Some(mode) => {
            TranscribeAction { mode }.stop_english(app, binding_id, reason, Some(session_id))
        }
        None => false,
    }
}

/// Save a finished Bangla recording to history without delaying the paste.
/// Call only after the last cancellation check, so cancelled recordings are
/// never kept.
fn save_bangla_history(app: &AppHandle, samples: Vec<f32>, text: String) {
    let history = Arc::clone(&app.state::<Arc<HistoryManager>>());
    tauri::async_runtime::spawn_blocking(move || {
        if let Err(error) = history.save_bangla_recording(&samples, text) {
            error!("Failed to save the Bangla history entry: {error}");
        }
    });
}

/// Run a saved Bangla recording through transcription and Romanization again, for
/// the Home page, on the route chosen now. If Romanization fails, the plain Bangla is returned only
/// when `has_text` is false, so a retry never replaces good text with worse.
/// Errors are the content-free codes used by the settings window.
pub(crate) async fn retranscribe_bangla(
    app: &AppHandle,
    samples: Vec<f32>,
    has_text: bool,
) -> Result<String, String> {
    let settings = get_settings(app);
    let never_cancelled = CancellationContext::new(|| false);
    let report = |error: BanglaSttError| {
        let route = BanglaRoute::chosen(&settings).unwrap_or(BanglaRoute::Online);
        let provider_id = route.provider_id(&settings);
        emit_transcription_error(app, SpeechLanguage::Bangla, error, &provider_id);
        error.event_code().to_string()
    };
    let route = bangla_route::ready_route(app, &settings).map_err(report)?;
    let audio = RecordedAudio::from_recorder(samples, SpeechLanguage::Bangla).map_err(report)?;
    let raw_bangla =
        bangla_route::transcribe(app, route, audio, &settings, never_cancelled.clone())
            .await
            .map_err(report)?
            .text;
    if !route.romanizes_online(&settings) {
        return Ok(raw_bangla);
    }

    let romanized = match RomanizationInput::new(raw_bangla.clone()) {
        Ok(input) => {
            romanize_bangla(input, &settings, never_cancelled, None)
                .await
                .result
        }
        Err(error) => Err(error),
    };
    match romanized {
        Ok(result) => Ok(result.romanized_text),
        Err(error) => {
            emit_bangla_romanization_error(app, error);
            if has_text {
                Err(error.event_code().to_string())
            } else {
                Ok(raw_bangla)
            }
        }
    }
}

/// Transcribe a saved English recording again, for the Home page, wherever
/// English runs now.
pub(crate) async fn retranscribe_english(
    app: &AppHandle,
    samples: Vec<f32>,
) -> Result<String, String> {
    let settings = get_settings(app);
    if settings.english_engine == EnglishEngine::Online {
        let result = match check_stt_setup(&settings, SpeechLanguage::English) {
            Ok(()) => {
                let never_cancelled = CancellationContext::new(|| false);
                english_online::transcribe_recording(samples, &settings, never_cancelled).await
            }
            Err(error) => Err(error),
        };
        return result.map_err(|error| {
            let provider_id = settings.stt_provider_id(SpeechLanguage::English);
            emit_transcription_error(app, SpeechLanguage::English, error, provider_id);
            error.event_code().to_string()
        });
    }

    let tm = Arc::clone(&app.state::<Arc<TranscriptionManager>>());
    tm.initiate_model_load();
    tauri::async_runtime::spawn_blocking(move || tm.transcribe(samples))
        .await
        .map_err(|e| format!("Transcription task panicked: {}", e))?
        .map_err(|e| e.to_string())
}

/// Paste on a worker thread. Pasting sleeps between steps, and a paste into
/// Kotha's own windows needs the main thread free to land.
fn spawn_paste_thread(paste: impl FnOnce() + Send + 'static) -> std::io::Result<()> {
    std::thread::Builder::new()
        .name("paste".into())
        .spawn(paste)
        .map(|_| ())
}

fn schedule_bangla_paste(
    app: &AppHandle,
    recording_manager: Arc<AudioRecordingManager>,
    cancel_generation: u64,
    text: String,
    latency: BanglaLatency,
    success_outcome: &'static str,
    notice_after_paste: Option<BanglaNotice>,
) {
    let app_for_paste = app.clone();
    let app_for_schedule_failure = app.clone();
    let paste_scheduled_at = Instant::now();
    let latency_for_paste = latency.clone();
    let latency_for_schedule_failure = latency;
    // Read before the paste thread exists, and so before the next recording can
    // start.
    let session = RECORDING_SESSION.load(Ordering::SeqCst);
    if let Err(error) = spawn_paste_thread(move || {
        if recording_manager.was_cancelled_since(cancel_generation) {
            let mut latency = latency_for_paste;
            latency.set_error("cancelled");
            latency.finish(
                &app_for_paste,
                "cancelled_before_paste",
                paste_scheduled_at.elapsed().as_millis(),
                0,
            );
            return;
        }
        let paste_started_at = Instant::now();
        // Shown only after the paste call returns so the overlay can never
        // interfere with delivering text to the focused application.
        let mut notice = notice_after_paste;
        match utils::paste(text.clone(), app_for_paste.clone()) {
            Ok(()) => latency_for_paste.finish(
                &app_for_paste,
                success_outcome,
                paste_scheduled_at.elapsed().as_millis(),
                paste_started_at.elapsed().as_millis(),
            ),
            Err(error) => {
                error!("Failed to paste Bangla result: {error}");
                let mut latency = latency_for_paste;
                latency.set_error("paste_failed");
                latency.finish(
                    &app_for_paste,
                    "paste_failed",
                    paste_scheduled_at.elapsed().as_millis(),
                    paste_started_at.elapsed().as_millis(),
                );
                let _ = app_for_paste.emit("paste-error", ());
                // A failed paste matters more than why Romanization fell back.
                notice = Some(
                    match utils::write_text_to_clipboard(&app_for_paste, &text) {
                        Ok(()) => PASTE_FAILED_COPIED_NOTICE,
                        Err(error) => {
                            error!("Failed to copy the Bangla result: {error}");
                            PASTE_FAILED_NOTICE
                        }
                    },
                );
            }
        }
        // A new recording may have started while this paste ran. The overlay and
        // tray icon then belong to it, so only the setup warning is updated.
        let owns_ui = RECORDING_SESSION.load(Ordering::SeqCst) == session;
        match notice {
            Some(notice) if owns_ui => show_bangla_notice(&app_for_paste, notice),
            Some(notice) if notice.setup_problem => {
                utils::set_bangla_setup_warning(&app_for_paste, true);
            }
            Some(_) => {}
            None => {
                // Both stages worked, so any earlier setup problem is fixed.
                utils::set_bangla_setup_warning(&app_for_paste, false);
                if owns_ui {
                    utils::hide_recording_overlay(&app_for_paste);
                }
            }
        }
        if owns_ui {
            change_tray_icon(&app_for_paste, TrayIconState::Idle);
        }
    }) {
        error!("Failed to schedule Bangla paste: {error}");
        let mut latency = latency_for_schedule_failure;
        latency.set_error("paste_schedule_failed");
        latency.finish(&app_for_schedule_failure, "paste_schedule_failed", 0, 0);
        show_bangla_notice(&app_for_schedule_failure, PASTE_FAILED_NOTICE);
        change_tray_icon(&app_for_schedule_failure, TrayIconState::Idle);
    }
}

/// Show a Bangla outcome in the overlay so it is visible while the settings
/// window is closed. A setup problem also raises the tray warning, which stays
/// until a Bangla setting is saved or a later run succeeds.
fn show_bangla_notice(app: &AppHandle, notice: BanglaNotice) {
    utils::show_overlay_notice(
        app,
        notice.kind,
        notice.message_key,
        notice.percentage,
        notice.duration,
    );
    if notice.setup_problem {
        utils::set_bangla_setup_warning(app, true);
    }
}

/// End a failed STT stage: tell the settings window, then show the notice, or
/// just hide the overlay when the failure has no notice (cancellation).
fn report_stt_failure(app: &AppHandle, error: BanglaSttError, provider_id: &str) {
    emit_transcription_error(app, SpeechLanguage::Bangla, error, provider_id);
    match stt_failure_notice(error, provider_id) {
        Some(notice) => show_bangla_notice(app, notice),
        None => utils::hide_recording_overlay(app),
    }
}

/// The same for online English, without the setup warning in the menu bar,
/// which is only about Bangla.
fn report_english_failure(app: &AppHandle, error: BanglaSttError, provider_id: &str) {
    emit_transcription_error(app, SpeechLanguage::English, error, provider_id);
    match stt_failure_notice(error, provider_id) {
        Some(notice) => utils::show_overlay_notice(
            app,
            notice.kind,
            notice.message_key,
            notice.percentage,
            notice.duration,
        ),
        None => utils::hide_recording_overlay(app),
    }
}

/// Tell the settings window why a recording could not be transcribed.
fn emit_transcription_error(
    app: &AppHandle,
    language: SpeechLanguage,
    error: BanglaSttError,
    provider_id: &str,
) {
    // Error variants are deliberately content-free. Do not add provider body,
    // API-key, audio, transcript, or endpoint details to this event or logs.
    warn!("{language:?} transcription failed: {}", error.event_code());
    let event = match language {
        SpeechLanguage::English => "english-transcription-error",
        SpeechLanguage::Bangla => "bangla-transcription-error",
    };
    let _ = app.emit(
        event,
        TranscriptionErrorEvent {
            error_type: error.event_code().to_string(),
            provider: provider_id.to_string(),
            percentage: match error {
                BanglaSttError::LocalModelDownloading { percentage } => Some(percentage),
                _ => None,
            },
        },
    );
}

fn emit_bangla_romanization_error(app: &AppHandle, error: RomanizationError) {
    // Keep the raw STT text private. The UI receives only a stable error code;
    // the action may then deliberately paste that already-verified text as the
    // configured fallback.
    warn!("Bangla Romanization failed: {}", error.event_code());
    let _ = app.emit(
        "bangla-romanization-error",
        BanglaRomanizationErrorEvent {
            error_type: error.event_code().to_string(),
        },
    );
}

fn should_use_streaming_overlay(style: OverlayStyle, is_streaming: bool) -> bool {
    style == OverlayStyle::Live && is_streaming
}

async fn post_process_transcription(settings: &AppSettings, transcription: &str) -> Option<String> {
    if is_blank_transcription(transcription) {
        debug!("Post-processing skipped because the transcription is empty");
        return None;
    }

    let provider = match settings.active_post_process_provider().cloned() {
        Some(provider) => provider,
        None => {
            debug!("Post-processing enabled but no provider is selected");
            return None;
        }
    };

    let model = settings
        .post_process_models
        .get(&provider.id)
        .cloned()
        .unwrap_or_default();

    if model.trim().is_empty() {
        debug!(
            "Post-processing skipped because provider '{}' has no model configured",
            provider.id
        );
        return None;
    }

    let selected_prompt_id = match &settings.post_process_selected_prompt_id {
        Some(id) => id.clone(),
        None => {
            debug!("Post-processing skipped because no prompt is selected");
            return None;
        }
    };

    let prompt = match settings
        .post_process_prompts
        .iter()
        .find(|prompt| prompt.id == selected_prompt_id)
    {
        Some(prompt) => prompt.prompt.clone(),
        None => {
            debug!(
                "Post-processing skipped because prompt '{}' was not found",
                selected_prompt_id
            );
            return None;
        }
    };

    if prompt.trim().is_empty() {
        debug!("Post-processing skipped because the selected prompt is empty");
        return None;
    }

    debug!(
        "Starting LLM post-processing with provider '{}' (model: {})",
        provider.id, model
    );

    let api_key = settings
        .post_process_api_keys
        .get(&provider.id)
        .cloned()
        .unwrap_or_default();

    // Ask these providers to skip reasoning/thinking — post-processing rarely
    // benefits from it and it adds seconds of latency. llm_client picks the
    // field the endpoint understands and retries without it if rejected.
    let disable_reasoning = matches!(provider.id.as_str(), "custom" | "openrouter");

    if provider.supports_structured_output {
        debug!("Using structured outputs for provider '{}'", provider.id);

        let system_prompt = build_system_prompt(&prompt);
        let user_content = transcription.to_string();

        // Handle Apple Intelligence separately since it uses native Swift APIs
        if provider.id == APPLE_INTELLIGENCE_PROVIDER_ID {
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            {
                if !apple_intelligence::check_apple_intelligence_availability() {
                    debug!(
                        "Apple Intelligence selected but not currently available on this device"
                    );
                    return None;
                }

                let token_limit = model.trim().parse::<i32>().unwrap_or(0);
                return match apple_intelligence::process_text_with_system_prompt(
                    &system_prompt,
                    &user_content,
                    token_limit,
                ) {
                    Ok(result) => {
                        if result.trim().is_empty() {
                            debug!("Apple Intelligence returned an empty response");
                            None
                        } else {
                            let result = strip_invisible_chars(&result);
                            debug!(
                                "Apple Intelligence post-processing succeeded. Output length: {} chars",
                                result.len()
                            );
                            Some(result)
                        }
                    }
                    Err(err) => {
                        error!("Apple Intelligence post-processing failed: {}", err);
                        None
                    }
                };
            }

            #[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
            {
                debug!("Apple Intelligence provider selected on unsupported platform");
                return None;
            }
        }

        // Define JSON schema for transcription output
        let json_schema = serde_json::json!({
            "type": "object",
            "properties": {
                (TRANSCRIPTION_FIELD): {
                    "type": "string",
                    "description": "The cleaned and processed transcription text"
                }
            },
            "required": [TRANSCRIPTION_FIELD],
            "additionalProperties": false
        });

        match crate::llm_client::send_chat_completion_with_schema(
            &provider,
            api_key.clone(),
            &model,
            user_content,
            Some(system_prompt),
            Some(json_schema),
            disable_reasoning,
        )
        .await
        {
            Ok(Some(content)) => {
                // Parse the JSON response to extract the transcription field
                let content = strip_think_block(&content);
                match serde_json::from_str::<serde_json::Value>(content) {
                    Ok(json) => {
                        if let Some(transcription_value) =
                            json.get(TRANSCRIPTION_FIELD).and_then(|t| t.as_str())
                        {
                            let result = strip_invisible_chars(transcription_value);
                            debug!(
                                "Structured output post-processing succeeded for provider '{}'. Output length: {} chars",
                                provider.id,
                                result.len()
                            );
                            return Some(result);
                        } else {
                            error!("Structured output response missing 'transcription' field");
                            return Some(strip_invisible_chars(content));
                        }
                    }
                    Err(e) => {
                        error!(
                            "Failed to parse structured output JSON: {}. Returning raw content.",
                            e
                        );
                        return Some(strip_invisible_chars(content));
                    }
                }
            }
            Ok(None) => {
                error!("LLM API response has no content");
                return None;
            }
            Err(e) => {
                warn!(
                    "Structured output failed for provider '{}': {}. Falling back to legacy mode.",
                    provider.id, e
                );
                // Fall through to legacy mode below
            }
        }
    }

    // Legacy mode: Replace ${output} variable in the prompt with the actual text
    let processed_prompt = prompt.replace("${output}", transcription);
    debug!("Processed prompt length: {} chars", processed_prompt.len());

    match crate::llm_client::send_chat_completion(
        &provider,
        api_key,
        &model,
        processed_prompt,
        disable_reasoning,
    )
    .await
    {
        Ok(Some(content)) => {
            let content = strip_invisible_chars(strip_think_block(&content));
            debug!(
                "LLM post-processing succeeded for provider '{}'. Output length: {} chars",
                provider.id,
                content.len()
            );
            Some(content)
        }
        Ok(None) => {
            error!("LLM API response has no content");
            None
        }
        Err(e) => {
            error!(
                "LLM post-processing failed for provider '{}': {}. Falling back to original transcription.",
                provider.id,
                e
            );
            None
        }
    }
}

async fn maybe_convert_chinese_variant(
    effective_language: &str,
    transcription: &str,
) -> Option<String> {
    // Gate on the language the model actually transcribed in (the effective
    // language), not the persisted intent. A leftover zh-Hans/zh-Hant intent
    // from a previously selected model must not run OpenCC S2T/T2S over output a
    // non-Chinese model produced — that would silently rewrite any shared CJK
    // characters (e.g. Japanese kanji) in the result.
    let is_simplified = effective_language == "zh-Hans";
    let is_traditional = effective_language == "zh-Hant";

    if !is_simplified && !is_traditional {
        debug!("effective language is not Simplified or Traditional Chinese; skipping conversion");
        return None;
    }

    debug!(
        "Starting Chinese variant conversion using OpenCC for language: {}",
        effective_language
    );

    // Use OpenCC to convert based on selected language
    let config = if is_simplified {
        // Convert Traditional Chinese to Simplified Chinese
        BuiltinConfig::Tw2sp
    } else {
        // Convert Simplified Chinese to Traditional Chinese
        BuiltinConfig::S2tw
    };

    match OpenCC::from_config(config) {
        Ok(converter) => {
            let converted = converter.convert(transcription);
            debug!(
                "OpenCC translation completed. Input length: {}, Output length: {}",
                transcription.len(),
                converted.len()
            );
            Some(converted)
        }
        Err(e) => {
            error!("Failed to initialize OpenCC converter: {}. Falling back to original transcription.", e);
            None
        }
    }
}

pub(crate) struct ProcessedTranscription {
    pub final_text: String,
    pub post_processed_text: Option<String>,
    pub post_process_prompt: Option<String>,
}

/// Resolve the persisted language *intent* into the language the currently-loaded
/// model will actually use — the same capability-aware coercion the transcription
/// paths apply (see [`crate::managers::model::effective_language`]). Post-processing
/// resolves it independently so it agrees with the language the transcription ran
/// in, without threading a value through the pipeline.
fn resolve_effective_language(app: &AppHandle, settings: &AppSettings) -> String {
    let tm = app.state::<Arc<TranscriptionManager>>();
    let model_manager = app.state::<Arc<ModelManager>>();
    let active_model = tm
        .get_current_model()
        .unwrap_or_else(|| settings.selected_model.clone());
    match model_manager.get_model_info(&active_model) {
        Some(info) => crate::managers::model::effective_language(
            &settings.selected_language,
            &info.supported_languages,
            info.supports_language_detection,
        ),
        None => settings.selected_language.clone(),
    }
}

pub(crate) async fn process_transcription_output(
    app: &AppHandle,
    transcription: &str,
    post_process: bool,
) -> ProcessedTranscription {
    let settings = get_settings(app);
    let mut final_text = transcription.to_string();
    let mut post_processed_text: Option<String> = None;
    let mut post_process_prompt: Option<String> = None;

    // Resolve the language the transcription actually ran in (the persisted
    // intent coerced against the loaded model's capabilities) so OpenCC keys off
    // the effective language rather than a possibly-stale intent.
    let effective_language = resolve_effective_language(app, &settings);
    if let Some(converted_text) =
        maybe_convert_chinese_variant(&effective_language, transcription).await
    {
        final_text = converted_text;
    }

    if post_process {
        if let Some(processed_text) = post_process_transcription(&settings, &final_text).await {
            post_processed_text = Some(processed_text.clone());
            final_text = processed_text;

            if let Some(prompt_id) = &settings.post_process_selected_prompt_id {
                if let Some(prompt) = settings
                    .post_process_prompts
                    .iter()
                    .find(|prompt| &prompt.id == prompt_id)
                {
                    post_process_prompt = Some(prompt.prompt.clone());
                }
            }
        }
    } else if final_text != transcription {
        post_processed_text = Some(final_text.clone());
    }

    ProcessedTranscription {
        final_text,
        post_processed_text,
        post_process_prompt,
    }
}

impl ShortcutAction for TranscribeAction {
    fn start(&self, app: &AppHandle, binding_id: &str, _shortcut_str: &str) {
        if !self.mode.is_english() {
            start_bangla_recording(app, binding_id);
            return;
        }

        let start_time = Instant::now();
        debug!("TranscribeAction::start called for binding: {}", binding_id);

        let settings = get_settings(app);
        let online = settings.english_engine == EnglishEngine::Online;
        if online {
            // Say what is missing now instead of after the user has talked.
            if let Err(error) = check_stt_setup(&settings, SpeechLanguage::English) {
                let provider_id = settings.stt_provider_id(SpeechLanguage::English);
                report_english_failure(app, error, provider_id);
                return;
            }
        }

        // Load model in the background
        let tm = app.state::<Arc<TranscriptionManager>>();
        let rm = app.state::<Arc<AudioRecordingManager>>();
        let live = app.state::<Arc<BanglaStreamingManager>>();

        // Load ASR model and VAD model in parallel
        let kickoff_started = Instant::now();
        if !online {
            tm.initiate_model_load();
        }
        let rm_clone = Arc::clone(&rm);
        std::thread::spawn(move || {
            if let Err(e) = rm_clone.preload_vad() {
                debug!("VAD pre-load failed: {}", e);
            }
        });
        let kickoff_elapsed = kickoff_started.elapsed();

        // Don't open the mic if nothing can transcribe the recording; the load
        // kicked off above fails and reports why.
        if !online && !tm.is_model_loaded() {
            if let Err(e) = app
                .state::<Arc<ModelManager>>()
                .get_model_path(&settings.selected_model)
            {
                warn!("Not starting recording: no model can transcribe it ({})", e);
                return;
            }
        }

        let binding_id = binding_id.to_string();
        RECORDING_SESSION.fetch_add(1, Ordering::SeqCst);
        let tray_started = Instant::now();
        change_tray_icon(app, TrayIconState::Recording);
        let tray_elapsed = tray_started.elapsed();

        // Get the microphone mode to determine audio feedback timing
        let plan_started = Instant::now();
        let is_always_on = settings.always_on_microphone;

        let selected_model_info = app
            .state::<Arc<ModelManager>>()
            .get_model_info(&settings.selected_model);

        // Use the app-facing model capability as the single pre-recording source
        // for live streaming decisions. Unknown support is represented as false
        // until the model registry is updated by discovery or runtime load.
        let model_supports_streaming = !online
            && selected_model_info
                .as_ref()
                .map(|m| m.supports_streaming)
                .unwrap_or(false);
        let sends_while_talking = online && settings.streams_audio(SpeechLanguage::English);
        let vad_policy = if !settings.vad_enabled {
            VadPolicy::Disabled
        } else if model_supports_streaming || sends_while_talking {
            VadPolicy::Streaming
        } else {
            VadPolicy::Offline
        };
        if model_supports_streaming {
            tm.start_stream();
        }
        if sends_while_talking {
            // Audio waits in a queue until the connection is open.
            live.start(&settings, SpeechLanguage::English);
        } else {
            live.cancel_active();
        }
        let plan_elapsed = plan_started.elapsed();

        // Sizing the overlay follows the same advertised capability. A model that
        // doesn't stream (or whose capability is not known yet) gets the compact
        // pill instead of an oversized transparent live window.
        let overlay_started = Instant::now();
        match settings.overlay_style {
            OverlayStyle::Live if model_supports_streaming => {
                utils::show_streaming_overlay(app, SpeechLanguage::English)
            }
            OverlayStyle::Live | OverlayStyle::Minimal => {
                show_recording_overlay(app, SpeechLanguage::English)
            }
            OverlayStyle::None => {} // show_overlay_state no-ops on None anyway
        }
        // Everything above runs before capture can begin, so each span here is
        // added keypress->capture latency.
        debug!(
            "start-path pre-recording steps: model_kickoff={:?} tray={:?} settings+stream_plan={:?} overlay={:?}",
            kickoff_elapsed,
            tray_elapsed,
            plan_elapsed,
            overlay_started.elapsed()
        );
        debug!("Microphone mode - always_on: {}", is_always_on);

        let deadline = Instant::now() + SpeechLanguage::English.max_recording();
        let mut recording_error: Option<String> = None;
        if is_always_on {
            // Always-on mode: Play audio feedback immediately, then apply mute after sound finishes
            debug!("Always-on mode: Playing audio feedback immediately");
            let rm_clone = Arc::clone(&rm);
            let app_clone = app.clone();
            // The blocking helper exits immediately if audio feedback is disabled,
            // so we can always reuse this thread to ensure mute happens right after playback.
            std::thread::spawn(move || {
                play_feedback_sound_blocking(&app_clone, SoundType::Start);
                rm_clone.apply_mute();
            });

            if let Err(e) = rm.try_start_recording(&binding_id, vad_policy) {
                debug!("Recording failed: {}", e);
                recording_error = Some(e);
            }
        } else {
            // On-demand mode: Start recording first, then play audio feedback, then apply mute
            // This allows the microphone to be activated before playing the sound
            debug!("On-demand mode: Starting recording first, then audio feedback");
            let recording_start_time = Instant::now();
            match rm.try_start_recording(&binding_id, vad_policy) {
                Ok(()) => {
                    debug!("Recording started in {:?}", recording_start_time.elapsed());
                    // Small delay to ensure microphone stream is active
                    let app_clone = app.clone();
                    let rm_clone = Arc::clone(&rm);
                    std::thread::spawn(move || {
                        std::thread::sleep(std::time::Duration::from_millis(100));
                        debug!("Handling delayed audio feedback/mute sequence");
                        // Helper handles disabled audio feedback by returning early, so we reuse it
                        // to keep mute sequencing consistent in every mode.
                        play_feedback_sound_blocking(&app_clone, SoundType::Start);
                        rm_clone.apply_mute();
                    });
                }
                Err(e) => {
                    debug!("Failed to start recording: {}", e);
                    recording_error = Some(e);
                }
            }
        }

        if recording_error.is_none() {
            let session_id = NEXT_RECORDING_SESSION_ID.fetch_add(1, Ordering::Relaxed);
            *ENGLISH_RECORDING_START.lock().unwrap() = Some(EnglishRecordingStart {
                session_id,
                binding_id: binding_id.clone(),
                online: online.then(|| settings.clone()),
            });
            stop_at_deadline(
                app,
                &binding_id,
                session_id,
                deadline,
                settings.push_to_talk,
            );
            // Dynamically register the cancel shortcut in a separate task to avoid deadlock
            shortcut::register_cancel_shortcut(app);
        } else {
            // Starting failed (for example due to blocked microphone permissions).
            // Revert UI state so we don't stay stuck in the recording overlay.
            tm.cancel_stream();
            live.cancel_active();
            utils::hide_recording_overlay(app);
            change_tray_icon(app, TrayIconState::Idle);
            if let Some(err) = recording_error {
                let error_type = if is_microphone_access_denied(&err) {
                    "microphone_permission_denied"
                } else if is_no_input_device_error(&err) {
                    "no_input_device"
                } else {
                    "unknown"
                };
                let _ = app.emit(
                    "recording-error",
                    RecordingErrorEvent {
                        error_type: error_type.to_string(),
                        detail: Some(err),
                    },
                );
            }
        }

        debug!(
            "TranscribeAction::start completed in {:?}",
            start_time.elapsed()
        );
    }

    fn stop(&self, app: &AppHandle, binding_id: &str, _shortcut_str: &str) {
        if !self.mode.is_english() {
            let _ = stop_bangla_recording(app, binding_id, StopReason::HotkeyRelease, None);
            return;
        }
        self.stop_english(app, binding_id, StopReason::HotkeyRelease, None);
    }
}

impl TranscribeAction {
    /// Stop an English recording, then transcribe and paste it. With
    /// `expected_session_id` this does nothing, and returns false, unless that
    /// recording is still the active one.
    fn stop_english(
        &self,
        app: &AppHandle,
        binding_id: &str,
        stop_reason: StopReason,
        expected_session_id: Option<u64>,
    ) -> bool {
        let recording_start = take_english_recording_start(binding_id, expected_session_id);
        if expected_session_id.is_some() && recording_start.is_none() {
            debug!("Ignoring a time limit for a recording that has ended: {binding_id}");
            return false;
        }
        let online = recording_start.and_then(|recording| recording.online);
        let limit_reached = stop_reason == StopReason::LimitReached;

        // Dropped right here on this device.
        let cancel_shortcut = online.is_some().then_some(CancelShortcutGuard(app.clone()));

        let stop_time = Instant::now();
        debug!(
            "TranscribeAction::stop called for binding: {} (reason={})",
            binding_id,
            stop_reason.diagnostic_value()
        );
        if limit_reached {
            let _ = app.emit("english-recording-limit-reached", ());
        }

        let ah = app.clone();
        let rm = Arc::clone(&app.state::<Arc<AudioRecordingManager>>());
        let tm = Arc::clone(&app.state::<Arc<TranscriptionManager>>());
        let live = Arc::clone(&app.state::<Arc<BanglaStreamingManager>>());
        let hm = Arc::clone(&app.state::<Arc<HistoryManager>>());

        change_tray_icon(app, TrayIconState::Transcribing);
        // Stop should give immediate visual feedback. Live streaming can keep
        // the larger panel, but it still switches from listening to a working
        // spinner while the stream finalizes. Non-streaming paths use the
        // compact transcribing pill (None no-ops in show_*).
        let style = get_settings(app).overlay_style;
        // Capture this before finalizing the stream so every later working state
        // targets the same overlay that was shown for this transcription.
        let use_streaming_overlay = should_use_streaming_overlay(style, tm.is_streaming());
        // The user did not stop at the limit, so say why it ended.
        match (use_streaming_overlay, limit_reached) {
            (true, true) => tm.emit_stream_working(StreamWorkKind::LimitReached),
            (true, false) => tm.emit_stream_working(StreamWorkKind::Transcribing),
            (false, true) => show_limit_reached_overlay(app),
            (false, false) => show_transcribing_overlay(app),
        }

        // Unmute before playing audio feedback so the stop sound is audible
        rm.remove_mute();

        // Play audio feedback for recording stop
        play_feedback_sound(app, SoundType::Stop);

        let binding_id = binding_id.to_string(); // Clone binding_id for the async task
        let post_process = self.mode.requests_post_processing();
        let cancel_generation = rm.cancel_generation();

        tauri::async_runtime::spawn(async move {
            let _guard = FinishGuard(ah.clone());
            let _cancel_shortcut = cancel_shortcut;
            debug!(
                "Starting async transcription task for binding: {}",
                binding_id
            );

            let stop_recording_time = Instant::now();
            let samples = if limit_reached {
                rm.stop_recording_without_buffer(&binding_id, cancel_generation)
            } else {
                rm.stop_recording(&binding_id, cancel_generation)
            };
            if let Some(mut samples) = samples {
                // Closing the microphone can add a few frames past the limit.
                samples.truncate(SpeechLanguage::English.max_samples());
                debug!(
                    "Recording stopped and samples retrieved in {:?}, sample count: {}",
                    stop_recording_time.elapsed(),
                    samples.len()
                );

                if rm.was_cancelled_since(cancel_generation) {
                    debug!("Transcription operation cancelled after recording stop");
                    tm.cancel_stream();
                    live.cancel_active();
                    utils::hide_recording_overlay(&ah);
                    change_tray_icon(&ah, TrayIconState::Idle);
                    return;
                }

                if samples.is_empty() {
                    debug!("Recording produced no audio samples; skipping persistence");
                    // Tear down any streaming worker so its channel doesn't leak
                    // and block the next start_stream.
                    tm.cancel_stream();
                    live.cancel_active();
                    utils::hide_recording_overlay(&ah);
                    change_tray_icon(&ah, TrayIconState::Idle);
                } else {
                    // Save WAV concurrently with transcription
                    let sample_count = samples.len();
                    let file_name = format!("kotha-{}.wav", chrono::Utc::now().timestamp());
                    let wav_path = hm.recordings_dir().join(&file_name);
                    let wav_path_for_verify = wav_path.clone();
                    let samples_for_wav = samples.clone();
                    let wav_handle = tauri::async_runtime::spawn_blocking(move || {
                        crate::audio_toolkit::save_wav_file(&wav_path, &samples_for_wav)
                    });

                    // Transcribe concurrently with WAV save. If a live stream was
                    // running, finalize it and use its text (all audio was already
                    // fed to the stream); otherwise batch-transcribe the samples.
                    let transcription_time = Instant::now();
                    let transcription_result = if let Some(settings) = &online {
                        let is_cancelled = {
                            let rm = Arc::clone(&rm);
                            move || rm.was_cancelled_since(cancel_generation)
                        };
                        let cancellation = CancellationContext::new(is_cancelled.clone());
                        let result = complete_unless_cancelled(
                            english_online::finish_recording(
                                &live,
                                samples,
                                settings,
                                cancellation,
                            ),
                            is_cancelled,
                        )
                        .await;
                        // Dropping an unfinished wait leaves its connection open.
                        live.cancel_active();
                        result
                            .unwrap_or(Err(BanglaSttError::Cancelled))
                            .map_err(anyhow::Error::new)
                    } else {
                        match tm.finalize_stream() {
                            // A finalized stream with usable text wins. An empty result
                            // (no active stream, produced nothing, or a finalize error
                            // after the engine was returned) falls back to a full batch
                            // transcription of the same audio. A finalize timeout is
                            // surfaced instead — the worker may still hold the engine,
                            // so a batch fallback would contend with it.
                            Ok(Some(text)) if !text.trim().is_empty() => Ok(text),
                            Ok(_) => tm.transcribe(samples),
                            Err(err) => Err(err),
                        }
                    };

                    // Await WAV save and verify
                    let wav_saved = match wav_handle.await {
                        Ok(Ok(())) => {
                            match crate::audio_toolkit::verify_wav_file(
                                &wav_path_for_verify,
                                sample_count,
                            ) {
                                Ok(()) => true,
                                Err(e) => {
                                    error!("WAV verification failed: {}", e);
                                    false
                                }
                            }
                        }
                        Ok(Err(e)) => {
                            error!("Failed to save WAV file: {}", e);
                            false
                        }
                        Err(e) => {
                            error!("WAV save task panicked: {}", e);
                            false
                        }
                    };

                    if rm.was_cancelled_since(cancel_generation) {
                        debug!("Transcription operation cancelled before output handling");
                        utils::hide_recording_overlay(&ah);
                        change_tray_icon(&ah, TrayIconState::Idle);
                        return;
                    }

                    match transcription_result {
                        Ok(transcription) => {
                            debug!(
                                "Transcription completed in {:?}: {} characters",
                                transcription_time.elapsed(),
                                transcription.chars().count()
                            );

                            if post_process {
                                if use_streaming_overlay {
                                    tm.emit_stream_working(StreamWorkKind::Polishing);
                                } else {
                                    show_processing_overlay(&ah);
                                }
                            }
                            let Some(processed) = complete_unless_cancelled(
                                process_transcription_output(&ah, &transcription, post_process),
                                || rm.was_cancelled_since(cancel_generation),
                            )
                            .await
                            else {
                                debug!("Transcription operation cancelled during output handling");
                                utils::hide_recording_overlay(&ah);
                                change_tray_icon(&ah, TrayIconState::Idle);
                                return;
                            };

                            if rm.was_cancelled_since(cancel_generation) {
                                debug!("Transcription operation cancelled before paste");
                                utils::hide_recording_overlay(&ah);
                                change_tray_icon(&ah, TrayIconState::Idle);
                                return;
                            }

                            // Save to history if WAV was saved
                            if wav_saved {
                                if let Err(err) = hm.save_entry(
                                    file_name,
                                    transcription,
                                    post_process,
                                    processed.post_processed_text.clone(),
                                    processed.post_process_prompt.clone(),
                                ) {
                                    error!("Failed to save history entry: {}", err);
                                }
                            }

                            if processed.final_text.is_empty() {
                                utils::hide_recording_overlay(&ah);
                                change_tray_icon(&ah, TrayIconState::Idle);
                            } else {
                                let ah_clone = ah.clone();
                                let paste_time = Instant::now();
                                let final_text = processed.final_text;
                                let rm_for_paste = Arc::clone(&rm);
                                // Read before the paste thread exists, and so
                                // before the next recording can start.
                                let session = RECORDING_SESSION.load(Ordering::SeqCst);
                                spawn_paste_thread(move || {
                                    if rm_for_paste.was_cancelled_since(cancel_generation) {
                                        debug!("Transcription operation cancelled before paste");
                                        utils::hide_recording_overlay(&ah_clone);
                                        change_tray_icon(&ah_clone, TrayIconState::Idle);
                                        return;
                                    }

                                    match utils::paste(final_text, ah_clone.clone()) {
                                        Ok(()) => debug!(
                                            "Text pasted successfully in {:?}",
                                            paste_time.elapsed()
                                        ),
                                        Err(e) => {
                                            error!("Failed to paste transcription: {}", e);
                                            let _ = ah_clone.emit("paste-error", ());
                                        }
                                    }
                                    // A new recording may have started while
                                    // this paste ran; the UI is now its.
                                    if RECORDING_SESSION.load(Ordering::SeqCst) == session {
                                        utils::hide_recording_overlay(&ah_clone);
                                        change_tray_icon(&ah_clone, TrayIconState::Idle);
                                    }
                                })
                                .unwrap_or_else(|e| {
                                    error!("Failed to start the paste thread: {:?}", e);
                                    utils::hide_recording_overlay(&ah);
                                    change_tray_icon(&ah, TrayIconState::Idle);
                                });
                            }
                        }
                        Err(err) => {
                            if rm.was_cancelled_since(cancel_generation) {
                                debug!(
                                    "Transcription operation cancelled after transcription error"
                                );
                                utils::hide_recording_overlay(&ah);
                                change_tray_icon(&ah, TrayIconState::Idle);
                                return;
                            }

                            error!("Transcription failed: {}", err);
                            // Save entry with empty text so user can retry
                            if wav_saved {
                                if let Err(save_err) = hm.save_entry(
                                    file_name,
                                    String::new(),
                                    post_process,
                                    None,
                                    None,
                                ) {
                                    error!("Failed to save failed history entry: {}", save_err);
                                }
                            }
                            match (&online, err.downcast_ref::<BanglaSttError>()) {
                                (Some(settings), Some(&error)) => {
                                    let provider_id =
                                        settings.stt_provider_id(SpeechLanguage::English);
                                    report_english_failure(&ah, error, provider_id);
                                }
                                _ => {
                                    // Surface the failure to the UI (toast). The full
                                    // message is also in kotha.log via the line above.
                                    let _ = ah.emit("transcription-error", err.to_string());
                                    utils::hide_recording_overlay(&ah);
                                }
                            }
                            change_tray_icon(&ah, TrayIconState::Idle);
                        }
                    }
                }
            } else {
                debug!("No samples retrieved from recording stop");
                // Tear down any streaming worker so its channel doesn't leak.
                tm.cancel_stream();
                live.cancel_active();
                utils::hide_recording_overlay(&ah);
                change_tray_icon(&ah, TrayIconState::Idle);
            }
        });

        debug!(
            "TranscribeAction::stop completed in {:?}",
            stop_time.elapsed()
        );
        true
    }
}

// Cancel Action
struct CancelAction;

impl ShortcutAction for CancelAction {
    fn start(&self, app: &AppHandle, _binding_id: &str, _shortcut_str: &str) {
        utils::cancel_current_operation(app);
    }

    fn stop(&self, _app: &AppHandle, _binding_id: &str, _shortcut_str: &str) {
        // Nothing to do on stop for cancel
    }
}

// Test Action
struct TestAction;

impl ShortcutAction for TestAction {
    fn start(&self, app: &AppHandle, binding_id: &str, shortcut_str: &str) {
        log::info!(
            "Shortcut ID '{}': Started - {} (App: {})", // Changed "Pressed" to "Started" for consistency
            binding_id,
            shortcut_str,
            app.package_info().name
        );
    }

    fn stop(&self, app: &AppHandle, binding_id: &str, shortcut_str: &str) {
        log::info!(
            "Shortcut ID '{}': Stopped - {} (App: {})", // Changed "Released" to "Stopped" for consistency
            binding_id,
            shortcut_str,
            app.package_info().name
        );
    }
}

// Static Action Map
pub static ACTION_MAP: Lazy<HashMap<String, Arc<dyn ShortcutAction>>> = Lazy::new(|| {
    let mut map = HashMap::new();
    map.insert(
        TRANSCRIBE_BINDING_ID.to_string(),
        Arc::new(TranscribeAction {
            mode: TranscriptionMode::Local,
        }) as Arc<dyn ShortcutAction>,
    );
    map.insert(
        TRANSCRIBE_WITH_POST_PROCESS_BINDING_ID.to_string(),
        Arc::new(TranscribeAction {
            mode: TranscriptionMode::LocalWithPostProcessing,
        }) as Arc<dyn ShortcutAction>,
    );
    map.insert(
        TRANSCRIBE_BANGLA_ROMANIZED_BINDING_ID.to_string(),
        Arc::new(TranscribeAction {
            mode: TranscriptionMode::BanglaRomanization,
        }) as Arc<dyn ShortcutAction>,
    );
    map.insert(
        "cancel".to_string(),
        Arc::new(CancelAction) as Arc<dyn ShortcutAction>,
    );
    map.insert(
        "test".to_string(),
        Arc::new(TestAction) as Arc<dyn ShortcutAction>,
    );
    map
});

#[cfg(test)]
mod tests {
    use super::{
        bangla_outcome_category, bangla_recording_matches, complete_unless_cancelled,
        is_blank_transcription, should_use_streaming_overlay, strip_think_block,
        take_english_recording_start, BanglaRecordingStart, EnglishRecordingStart,
        ENGLISH_RECORDING_START,
    };
    use crate::bangla_diagnostics::BanglaDiagnosticOutcomeCategory;
    use crate::bangla_route::BanglaRoute;
    use crate::settings::OverlayStyle;
    use std::future;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    use std::thread;
    use std::time::{Duration, Instant};

    #[test]
    fn blank_transcription_is_detected() {
        assert!(is_blank_transcription(""));
        assert!(is_blank_transcription("   "));
        assert!(is_blank_transcription("\t\n  \r\n"));
    }

    #[test]
    fn non_blank_transcription_is_kept() {
        assert!(!is_blank_transcription("hello"));
        assert!(!is_blank_transcription("  hello  "));
    }

    #[test]
    fn bangla_terminal_outcomes_have_stable_diagnostic_categories() {
        assert_eq!(
            bangla_outcome_category("pasted_romanized"),
            BanglaDiagnosticOutcomeCategory::Romanized
        );
        assert_eq!(
            bangla_outcome_category("pasted_raw"),
            BanglaDiagnosticOutcomeCategory::RawBangla
        );
        assert_eq!(
            bangla_outcome_category("pasted_raw_after_romanization_error"),
            BanglaDiagnosticOutcomeCategory::RomanizationFallback
        );
        assert_eq!(
            bangla_outcome_category("cancelled_during_stt"),
            BanglaDiagnosticOutcomeCategory::Cancelled
        );
        assert_eq!(
            bangla_outcome_category("stt_failed"),
            BanglaDiagnosticOutcomeCategory::Failed
        );
    }

    #[test]
    fn bangla_deadline_only_matches_its_own_active_session() {
        let recording = BanglaRecordingStart {
            session_id: 42,
            binding_id: "transcribe_bangla_romanized".to_string(),
            started_at: Instant::now(),
            route: BanglaRoute::Online,
            stt_provider: "deepgram".to_string(),
            stt_model: "nova-3".to_string(),
            streaming: true,
            prepared_romanization: None,
        };

        assert!(bangla_recording_matches(
            &recording,
            "transcribe_bangla_romanized",
            Some(42)
        ));
        assert!(!bangla_recording_matches(
            &recording,
            "transcribe_bangla_romanized",
            Some(41)
        ));
        assert!(!bangla_recording_matches(
            &recording,
            "transcribe",
            Some(42)
        ));
        assert!(bangla_recording_matches(
            &recording,
            "transcribe_bangla_romanized",
            None
        ));
    }

    #[test]
    fn an_english_time_limit_stops_only_its_own_recording() {
        *ENGLISH_RECORDING_START.lock().unwrap() = Some(EnglishRecordingStart {
            session_id: 42,
            binding_id: "transcribe".to_string(),
            online: None,
        });
        // The timers of an earlier recording and of another shortcut.
        assert!(take_english_recording_start("transcribe", Some(41)).is_none());
        assert!(take_english_recording_start("transcribe_with_post_process", Some(42)).is_none());

        assert!(take_english_recording_start("transcribe", Some(42)).is_some());
        // Already stopped, so neither a key nor the timer finds it again.
        assert!(take_english_recording_start("transcribe", None).is_none());
    }

    #[test]
    fn completed_operation_returns_its_output() {
        let result = tauri::async_runtime::block_on(complete_unless_cancelled(
            future::ready("done"),
            || false,
        ));

        assert_eq!(result, Some("done"));
    }

    #[test]
    fn pending_operation_stops_after_cancellation() {
        let cancelled = Arc::new(AtomicBool::new(false));
        let cancelled_for_thread = Arc::clone(&cancelled);
        let cancel_thread = thread::spawn(move || {
            thread::sleep(Duration::from_millis(10));
            cancelled_for_thread.store(true, Ordering::Release);
        });

        let result = tauri::async_runtime::block_on(complete_unless_cancelled(
            future::pending::<()>(),
            || cancelled.load(Ordering::Acquire),
        ));

        cancel_thread.join().unwrap();
        assert_eq!(result, None);
    }

    #[test]
    fn leading_think_block_is_stripped() {
        assert_eq!(
            strip_think_block("<think>pondering...</think>Cleaned text."),
            "Cleaned text."
        );
        assert_eq!(
            strip_think_block("  \n<think>multi\nline</think>\n  Cleaned text."),
            "Cleaned text."
        );
    }

    #[test]
    fn content_without_think_block_is_unchanged() {
        assert_eq!(strip_think_block("Cleaned text."), "Cleaned text.");
        assert_eq!(
            strip_think_block("Mentions <think> mid-sentence."),
            "Mentions <think> mid-sentence."
        );
        // Unclosed block: leave untouched rather than guess
        assert_eq!(
            strip_think_block("<think>never closed"),
            "<think>never closed"
        );
    }

    #[test]
    fn live_overlay_uses_streaming_states_only_for_streaming_models() {
        assert!(should_use_streaming_overlay(OverlayStyle::Live, true));
        assert!(!should_use_streaming_overlay(OverlayStyle::Live, false));
        assert!(!should_use_streaming_overlay(OverlayStyle::Minimal, true));
        assert!(!should_use_streaming_overlay(OverlayStyle::None, true));
    }
}
