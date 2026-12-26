use crate::actions::ACTION_MAP;
use crate::managers::audio::AudioRecordingManager;
use crate::shortcut::double_tap::TapGesture;
use crate::shortcut::fn_key::allow_fn_recording;
use crate::shortcut::tap_timing::{IGNORE_START_AFTER_STOP, IGNORE_STOP_AFTER_START};
use crate::transcription_mode::is_transcription_binding;
use log::{debug, error, info, warn};
use std::sync::mpsc::{self, Sender};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};
use tokio::sync::oneshot;

const DEBOUNCE: Duration = Duration::from_millis(30);
const RELEASE_GRACE: Duration = Duration::from_millis(50);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PttAction {
    Passthrough,
    DeferRelease,
    CancelRelease,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TapAction {
    Start,
    Stop,
    Ignore,
}

/// Decide what an Fn tap does. `tap_recording_age` is the age of the active
/// recording if taps started it; taps never affect other recordings.
/// `since_tap_stop` is the time since a tap last stopped one.
fn classify_tap(
    gesture: TapGesture,
    idle: bool,
    tap_recording_age: Option<Duration>,
    since_tap_stop: Option<Duration>,
) -> TapAction {
    let just_started = tap_recording_age.is_some_and(|age| age < IGNORE_STOP_AFTER_START);
    let just_stopped = since_tap_stop.is_some_and(|age| age < IGNORE_START_AFTER_STOP);
    match gesture {
        TapGesture::Double | TapGesture::Triple if idle && !just_stopped => TapAction::Start,
        TapGesture::Single if tap_recording_age.is_some() && !just_started => TapAction::Stop,
        _ => TapAction::Ignore,
    }
}

struct PendingRelease {
    binding_id: String,
    hotkey_string: String,
    deadline: Instant,
}

/// Commands processed sequentially by the coordinator thread.
enum Command {
    Input {
        binding_id: String,
        hotkey_string: String,
        is_pressed: bool,
        push_to_talk: bool,
    },
    /// Fn tap gesture. `binding_id` is the route it should start, if any.
    Tap {
        binding_id: Option<&'static str>,
        source: &'static str,
        gesture: TapGesture,
    },
    Cancel {
        recording_was_active: bool,
    },
    LimitReached {
        binding_id: String,
        session_id: u64,
        push_to_talk: bool,
    },
    ProcessingFinished,
    /// Keep recordings from starting, if none is active. Answers whether it did.
    HoldIfIdle(oneshot::Sender<bool>),
    ReleaseHold,
}

/// Pipeline lifecycle, owned exclusively by the coordinator thread.
enum Stage {
    Idle,
    Recording(String), // binding_id
    Processing,
    /// An update is being installed, so nothing may start.
    Held,
}

fn classify_ptt_event(
    pending_release_binding: Option<&str>,
    is_pressed: bool,
    push_to_talk: bool,
    binding_id: &str,
    recording_binding: Option<&str>,
) -> PttAction {
    if !push_to_talk {
        return PttAction::Passthrough;
    }

    if is_pressed {
        if pending_release_binding == Some(binding_id) {
            PttAction::CancelRelease
        } else {
            PttAction::Passthrough
        }
    } else if recording_binding == Some(binding_id) && pending_release_binding.is_none() {
        PttAction::DeferRelease
    } else {
        PttAction::Passthrough
    }
}

fn consume_suppressed_input(
    suppressed_until_release: &mut Option<String>,
    binding_id: &str,
    is_pressed: bool,
) -> bool {
    if suppressed_until_release.as_deref() != Some(binding_id) {
        return false;
    }
    if !is_pressed {
        *suppressed_until_release = None;
    }
    true
}

fn should_suppress_after_limit(
    push_to_talk: bool,
    pending_release_binding: Option<&str>,
    binding_id: &str,
) -> bool {
    push_to_talk && pending_release_binding != Some(binding_id)
}

/// Serialises all transcription lifecycle events through a single thread
/// to eliminate race conditions between keyboard shortcuts, signals, and
/// the async transcribe-paste pipeline.
pub struct TranscriptionCoordinator {
    tx: Sender<Command>,
}

pub fn is_transcribe_binding(id: &str) -> bool {
    is_transcription_binding(id)
}

impl TranscriptionCoordinator {
    pub fn new(app: AppHandle) -> Self {
        let (tx, rx) = mpsc::channel();

        thread::spawn(move || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let mut stage = Stage::Idle;
                let mut last_press: Option<Instant> = None;
                let mut pending_release: Option<PendingRelease> = None;
                let mut suppressed_until_release: Option<String> = None;
                // When Fn taps started the active recording. Only meaningful
                // while `stage` is Recording.
                let mut tap_started_at: Option<Instant> = None;
                let mut tap_stopped_at: Option<Instant> = None;

                loop {
                    let cmd = if let Some(pending) = &pending_release {
                        match rx.recv_timeout(
                            pending.deadline.saturating_duration_since(Instant::now()),
                        ) {
                            Ok(cmd) => cmd,
                            Err(mpsc::RecvTimeoutError::Timeout) => {
                                if let Some(pending) = pending_release.take() {
                                    if matches!(&stage, Stage::Recording(id) if id == &pending.binding_id)
                                    {
                                        stop(
                                            &app,
                                            &mut stage,
                                            &pending.binding_id,
                                            &pending.hotkey_string,
                                        );
                                    }
                                }
                                continue;
                            }
                            Err(mpsc::RecvTimeoutError::Disconnected) => break,
                        }
                    } else {
                        match rx.recv() {
                            Ok(cmd) => cmd,
                            Err(_) => break,
                        }
                    };

                    match cmd {
                        Command::Input {
                            binding_id,
                            hotkey_string,
                            is_pressed,
                            push_to_talk,
                        } => {
                            if consume_suppressed_input(
                                &mut suppressed_until_release,
                                &binding_id,
                                is_pressed,
                            ) {
                                if !is_pressed {
                                    last_press = None;
                                }
                                debug!(
                                    "Suppressing '{}' input until the post-limit key release",
                                    binding_id
                                );
                                continue;
                            }

                            let pending_release_binding = pending_release
                                .as_ref()
                                .map(|pending| pending.binding_id.as_str());
                            let recording_binding = match &stage {
                                Stage::Recording(id) => Some(id.as_str()),
                                _ => None,
                            };

                            match classify_ptt_event(
                                pending_release_binding,
                                is_pressed,
                                push_to_talk,
                                &binding_id,
                                recording_binding,
                            ) {
                                PttAction::CancelRelease => {
                                    pending_release = None;
                                    continue;
                                }
                                PttAction::DeferRelease => {
                                    pending_release = Some(PendingRelease {
                                        binding_id,
                                        hotkey_string,
                                        deadline: Instant::now() + RELEASE_GRACE,
                                    });
                                    continue;
                                }
                                PttAction::Passthrough => {}
                            }

                            // Debounce rapid-fire press events (key repeat / double-tap).
                            // Push-to-talk releases may be deferred above to absorb X11 auto-repeat.
                            if is_pressed {
                                let now = Instant::now();
                                if last_press.is_some_and(|t| now.duration_since(t) < DEBOUNCE) {
                                    debug!("Debounced press for '{binding_id}'");
                                    continue;
                                }
                                last_press = Some(now);
                            }

                            if push_to_talk {
                                if is_pressed && matches!(stage, Stage::Idle) {
                                    tap_started_at = None;
                                    start(&app, &mut stage, &binding_id, &hotkey_string);
                                } else if !is_pressed
                                    && matches!(&stage, Stage::Recording(id) if id == &binding_id)
                                {
                                    stop(&app, &mut stage, &binding_id, &hotkey_string);
                                }
                            } else if is_pressed {
                                match &stage {
                                    Stage::Idle => {
                                        tap_started_at = None;
                                        start(&app, &mut stage, &binding_id, &hotkey_string);
                                    }
                                    Stage::Recording(id) if id == &binding_id => {
                                        stop(&app, &mut stage, &binding_id, &hotkey_string);
                                    }
                                    _ => {
                                        debug!("Ignoring press for '{binding_id}': pipeline busy")
                                    }
                                }
                            }
                        }
                        Command::Tap {
                            binding_id,
                            source,
                            gesture,
                        } => {
                            let recording_binding = match &stage {
                                Stage::Recording(id) => Some(id.clone()),
                                _ => None,
                            };
                            let tap_recording_age = recording_binding
                                .as_ref()
                                .and(tap_started_at)
                                .map(|started| started.elapsed());
                            match classify_tap(
                                gesture,
                                matches!(stage, Stage::Idle),
                                tap_recording_age,
                                tap_stopped_at.map(|stopped| stopped.elapsed()),
                            ) {
                                TapAction::Start => {
                                    if let Some(binding_id) =
                                        binding_id.filter(|_| allow_fn_recording(&app))
                                    {
                                        start(&app, &mut stage, binding_id, source);
                                        tap_started_at = Some(Instant::now());
                                    }
                                }
                                TapAction::Stop => {
                                    // Stop the route that is recording, even if
                                    // the setting changed in the meantime.
                                    if let Some(id) = recording_binding {
                                        pending_release = None;
                                        tap_stopped_at = Some(Instant::now());
                                        stop(&app, &mut stage, &id, source);
                                    }
                                }
                                TapAction::Ignore => {
                                    debug!("Ignoring Fn {gesture:?} tap")
                                }
                            }
                        }
                        Command::Cancel {
                            recording_was_active,
                        } => {
                            pending_release = None;
                            // Don't reset during processing — wait for the pipeline to finish.
                            if !matches!(stage, Stage::Processing)
                                && (recording_was_active || matches!(stage, Stage::Recording(_)))
                            {
                                stage = Stage::Idle;
                            }
                        }
                        Command::LimitReached {
                            binding_id,
                            session_id,
                            push_to_talk,
                        } => {
                            // A push-to-talk release may already be in its X11
                            // grace window when the deadline arrives. In that
                            // case no future release event is coming, so do not
                            // leave the binding suppressed after processing.
                            // A recording started by Fn taps has no held key at all.
                            let suppress_until_release = should_suppress_after_limit(
                                push_to_talk && tap_started_at.is_none(),
                                pending_release
                                    .as_ref()
                                    .map(|pending| pending.binding_id.as_str()),
                                &binding_id,
                            );
                            pending_release = None;
                            if matches!(&stage, Stage::Recording(id) if id == &binding_id)
                                && crate::actions::stop_recording_at_limit(
                                    &app,
                                    &binding_id,
                                    session_id,
                                )
                            {
                                stage = Stage::Processing;
                                if suppress_until_release {
                                    suppressed_until_release = Some(binding_id);
                                }
                            }
                        }
                        Command::ProcessingFinished => {
                            if !matches!(stage, Stage::Held) {
                                stage = Stage::Idle;
                            }
                        }
                        Command::HoldIfIdle(answer) => {
                            let held = hold(&mut stage);
                            // Without a listener nobody would release it again.
                            if answer.send(held).is_err() && held {
                                stage = Stage::Idle;
                            }
                        }
                        Command::ReleaseHold => {
                            if matches!(stage, Stage::Held) {
                                stage = Stage::Idle;
                            }
                        }
                    }
                }
                debug!("Transcription coordinator exited");
            }));
            if let Err(e) = result {
                error!("Transcription coordinator panicked: {e:?}");
            }
        });

        Self { tx }
    }

    /// Send a keyboard/signal input event for a transcribe binding.
    /// For signal-based toggles, use `is_pressed: true` and `push_to_talk: false`.
    pub fn send_input(
        &self,
        binding_id: &str,
        hotkey_string: &str,
        is_pressed: bool,
        push_to_talk: bool,
    ) {
        if self
            .tx
            .send(Command::Input {
                binding_id: binding_id.to_string(),
                hotkey_string: hotkey_string.to_string(),
                is_pressed,
                push_to_talk,
            })
            .is_err()
        {
            warn!("Transcription coordinator channel closed");
        }
    }

    /// Send an Fn tap gesture. `binding_id` is the route it should start, if any.
    pub(crate) fn send_tap(
        &self,
        binding_id: Option<&'static str>,
        source: &'static str,
        gesture: TapGesture,
    ) {
        if self
            .tx
            .send(Command::Tap {
                binding_id,
                source,
                gesture,
            })
            .is_err()
        {
            warn!("Transcription coordinator channel closed");
        }
    }

    pub fn notify_cancel(&self, recording_was_active: bool) {
        if self
            .tx
            .send(Command::Cancel {
                recording_was_active,
            })
            .is_err()
        {
            warn!("Transcription coordinator channel closed");
        }
    }

    /// Stop a recording that reached the limit for its language.
    pub fn request_limit_stop(&self, binding_id: &str, session_id: u64, push_to_talk: bool) {
        if self
            .tx
            .send(Command::LimitReached {
                binding_id: binding_id.to_string(),
                session_id,
                push_to_talk,
            })
            .is_err()
        {
            warn!("Transcription coordinator channel closed");
        }
    }

    pub fn notify_processing_finished(&self) {
        if self.tx.send(Command::ProcessingFinished).is_err() {
            warn!("Transcription coordinator channel closed");
        }
    }

    /// Keep new recordings from starting. Returns false, and changes nothing,
    /// while one is active or being transcribed.
    pub(crate) async fn hold_if_idle(&self) -> bool {
        let (answer, idle) = oneshot::channel();
        // A coordinator that stopped cannot record either.
        self.tx.send(Command::HoldIfIdle(answer)).is_err() || idle.await.unwrap_or(true)
    }

    pub(crate) fn release_hold(&self) {
        if self.tx.send(Command::ReleaseHold).is_err() {
            warn!("Transcription coordinator channel closed");
        }
    }
}

/// Go from idle to held. Anything else stays as it is.
fn hold(stage: &mut Stage) -> bool {
    let idle = matches!(stage, Stage::Idle);
    if idle {
        info!("Recordings are on hold for an update");
        *stage = Stage::Held;
    }
    idle
}

fn start(app: &AppHandle, stage: &mut Stage, binding_id: &str, hotkey_string: &str) {
    let Some(action) = ACTION_MAP.get(binding_id) else {
        warn!("No action in ACTION_MAP for '{binding_id}'");
        return;
    };
    action.start(app, binding_id, hotkey_string);
    if app
        .try_state::<Arc<AudioRecordingManager>>()
        .is_some_and(|a| a.is_recording())
    {
        *stage = Stage::Recording(binding_id.to_string());
    } else {
        debug!("Start for '{binding_id}' did not begin recording; staying idle");
    }
}

fn stop(app: &AppHandle, stage: &mut Stage, binding_id: &str, hotkey_string: &str) {
    let Some(action) = ACTION_MAP.get(binding_id) else {
        warn!("No action in ACTION_MAP for '{binding_id}'");
        return;
    };
    action.stop(app, binding_id, hotkey_string);
    *stage = Stage::Processing;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transcription_mode::TRANSCRIBE_BANGLA_ROMANIZED_BINDING_ID;

    #[test]
    fn an_update_never_interrupts_a_recording() {
        let mut stage = Stage::Recording("transcribe".into());
        assert!(!hold(&mut stage));
        assert!(matches!(stage, Stage::Recording(_)));

        let mut stage = Stage::Processing;
        assert!(!hold(&mut stage));
        assert!(matches!(stage, Stage::Processing));

        let mut stage = Stage::Idle;
        assert!(hold(&mut stage));
        assert!(matches!(stage, Stage::Held));
        assert!(!hold(&mut stage), "only one update at a time");
    }

    #[test]
    fn bangla_binding_is_recognized_as_a_transcription_binding() {
        assert!(is_transcribe_binding(
            TRANSCRIBE_BANGLA_ROMANIZED_BINDING_ID
        ));
        assert!(!is_transcribe_binding("cancel"));
    }

    #[test]
    fn push_to_talk_release_while_recording_defers_release() {
        assert_eq!(
            classify_ptt_event(None, false, true, "transcribe", Some("transcribe")),
            PttAction::DeferRelease
        );
    }

    #[test]
    fn bangla_push_to_talk_release_defers_release() {
        assert_eq!(
            classify_ptt_event(
                None,
                false,
                true,
                TRANSCRIBE_BANGLA_ROMANIZED_BINDING_ID,
                Some(TRANSCRIBE_BANGLA_ROMANIZED_BINDING_ID)
            ),
            PttAction::DeferRelease
        );
    }

    #[test]
    fn post_limit_key_repeat_is_suppressed_until_release() {
        let binding = TRANSCRIBE_BANGLA_ROMANIZED_BINDING_ID;
        let mut suppressed = Some(binding.to_string());

        assert!(consume_suppressed_input(&mut suppressed, binding, true));
        assert_eq!(suppressed.as_deref(), Some(binding));
        assert!(consume_suppressed_input(&mut suppressed, binding, false));
        assert_eq!(suppressed, None);
        assert!(!consume_suppressed_input(&mut suppressed, binding, true));
    }

    #[test]
    fn release_already_in_grace_window_does_not_leave_limit_suppression() {
        let binding = TRANSCRIBE_BANGLA_ROMANIZED_BINDING_ID;
        assert!(!should_suppress_after_limit(true, Some(binding), binding));
        assert!(should_suppress_after_limit(true, None, binding));
        assert!(should_suppress_after_limit(
            true,
            Some("transcribe"),
            binding
        ));
        assert!(!should_suppress_after_limit(false, None, binding));
    }

    const LONG_AGO: Option<Duration> = Some(Duration::from_secs(60));

    #[test]
    fn double_and_triple_taps_start_only_when_idle() {
        for gesture in [TapGesture::Double, TapGesture::Triple] {
            for since_tap_stop in [None, LONG_AGO] {
                assert_eq!(
                    classify_tap(gesture, true, None, since_tap_stop),
                    TapAction::Start
                );
            }
            // Processing, or a recording started by another shortcut or by taps.
            for tap_recording_age in [None, LONG_AGO] {
                assert_eq!(
                    classify_tap(gesture, false, tap_recording_age, None),
                    TapAction::Ignore
                );
            }
        }
    }

    #[test]
    fn single_tap_stops_only_recordings_that_taps_started() {
        let stop = |idle, age| classify_tap(TapGesture::Single, idle, age, None);
        assert_eq!(stop(false, LONG_AGO), TapAction::Stop);
        assert_eq!(stop(false, None), TapAction::Ignore);
        assert_eq!(stop(true, None), TapAction::Ignore);
    }

    #[test]
    fn extra_taps_do_not_undo_a_start_or_stop() {
        assert_eq!(
            classify_tap(TapGesture::Single, false, Some(Duration::ZERO), None),
            TapAction::Ignore
        );
        for gesture in [TapGesture::Double, TapGesture::Triple] {
            assert_eq!(
                classify_tap(gesture, true, None, Some(Duration::ZERO)),
                TapAction::Ignore
            );
        }
    }

    #[test]
    fn push_to_talk_press_matching_pending_release_cancels_release() {
        assert_eq!(
            classify_ptt_event(
                Some("transcribe"),
                true,
                true,
                "transcribe",
                Some("transcribe")
            ),
            PttAction::CancelRelease
        );
    }

    #[test]
    fn toggle_mode_press_and_release_pass_through() {
        assert_eq!(
            classify_ptt_event(
                Some("transcribe"),
                true,
                false,
                "transcribe",
                Some("transcribe")
            ),
            PttAction::Passthrough
        );
        assert_eq!(
            classify_ptt_event(None, false, false, "transcribe", Some("transcribe")),
            PttAction::Passthrough
        );
    }

    #[test]
    fn press_for_different_binding_than_pending_release_passes_through() {
        assert_eq!(
            classify_ptt_event(
                Some("transcribe"),
                true,
                true,
                TRANSCRIBE_BANGLA_ROMANIZED_BINDING_ID,
                Some("transcribe")
            ),
            PttAction::Passthrough
        );
    }

    #[test]
    fn press_matching_pending_release_cancels_without_recording_state() {
        assert_eq!(
            classify_ptt_event(Some("transcribe"), true, true, "transcribe", None),
            PttAction::CancelRelease
        );
    }

    // ---------------------------------------------------------------------
    // Sequence-level regression coverage for issue #1539.
    //
    // Under X11 key auto-repeat, holding a push-to-talk key does not emit one
    // long press. It emits the initial press followed by a stream of
    // synthesized release/press pairs, then a single genuine release on key-up.
    // Before the fix, every synthesized release passed straight through and
    // stopped recording, so holding the key "rapidly toggled" recording on and
    // off. The fix defers each release for a short grace window and cancels it
    // when the matching auto-repeat press arrives.
    //
    // The unit tests above assert `classify_ptt_event` in isolation. The
    // simulator below threads that classifier through the same `pending_release`
    // / `stage` state transitions the coordinator loop performs (lines that
    // handle `Command::Input` and the `recv_timeout` grace expiry), so a whole
    // event burst can be exercised deterministically without a Tauri AppHandle
    // or real timers.
    // ---------------------------------------------------------------------

    const BINDING: &str = "transcribe";

    #[derive(Clone, Copy)]
    enum Ev {
        /// A key-down event (real initial press or a synthesized auto-repeat press).
        Press,
        /// A key-up event (synthesized auto-repeat release or the genuine key-up).
        Release,
        /// The `RELEASE_GRACE` window elapsed with no cancelling press arriving.
        Grace,
    }

    #[derive(Debug, PartialEq, Eq)]
    enum SimStage {
        Idle,
        Recording,
        Processing,
    }

    struct SimResult {
        starts: u32,
        stops: u32,
        stage: SimStage,
    }

    /// Mirror of the coordinator loop's decision logic for a single push-to-talk
    /// binding: it calls the real `classify_ptt_event` and applies the exact same
    /// Defer / Cancel / debounce / start / stop transitions.
    fn simulate(events: &[Ev]) -> SimResult {
        let mut stage = SimStage::Idle;
        let mut pending: Option<String> = None;
        let mut last_press_ms: Option<u64> = None;
        let mut clock_ms: u64 = 0;
        let mut starts = 0u32;
        let mut stops = 0u32;
        let debounce_ms = DEBOUNCE.as_millis() as u64;

        for ev in events {
            // Auto-repeat events arrive a few ms apart, well inside DEBOUNCE.
            clock_ms += 5;

            match ev {
                Ev::Grace => {
                    // Coordinator's `RecvTimeoutError::Timeout` arm: fire the
                    // deferred release iff we are still recording that binding.
                    if let Some(pending_binding) = pending.take() {
                        if stage == SimStage::Recording && pending_binding == BINDING {
                            stage = SimStage::Processing;
                            stops += 1;
                        }
                    }
                }
                Ev::Press | Ev::Release => {
                    let is_pressed = matches!(ev, Ev::Press);
                    let pending_binding = pending.as_deref();
                    let recording_binding = if stage == SimStage::Recording {
                        Some(BINDING)
                    } else {
                        None
                    };

                    match classify_ptt_event(
                        pending_binding,
                        is_pressed,
                        true, // push_to_talk
                        BINDING,
                        recording_binding,
                    ) {
                        PttAction::CancelRelease => {
                            pending = None;
                            continue;
                        }
                        PttAction::DeferRelease => {
                            pending = Some(BINDING.to_string());
                            continue;
                        }
                        PttAction::Passthrough => {}
                    }

                    if is_pressed {
                        if last_press_ms.is_some_and(|t| clock_ms - t < debounce_ms) {
                            continue;
                        }
                        last_press_ms = Some(clock_ms);
                    }

                    if is_pressed && stage == SimStage::Idle {
                        stage = SimStage::Recording;
                        starts += 1;
                    } else if !is_pressed && stage == SimStage::Recording {
                        stage = SimStage::Processing;
                        stops += 1;
                    }
                }
            }
        }

        SimResult {
            starts,
            stops,
            stage,
        }
    }

    /// Initial press plus several synthesized release/press pairs, as X11 emits
    /// while a push-to-talk key is held down.
    fn autorepeat_burst() -> Vec<Ev> {
        let mut events = vec![Ev::Press];
        for _ in 0..6 {
            events.push(Ev::Release);
            events.push(Ev::Press);
        }
        events
    }

    /// Regression for #1539: a burst of X11 auto-repeat release/press pairs must
    /// not stop recording. Before the fix the first synthesized release stopped
    /// recording immediately (stops == 1, stage left Recording), which produced
    /// the rapid on/off toggling. With the fix the releases are coalesced and
    /// recording stays continuously active for the whole burst.
    #[test]
    fn x11_autorepeat_burst_does_not_toggle_recording() {
        let result = simulate(&autorepeat_burst());
        assert_eq!(result.starts, 1, "recording should start exactly once");
        assert_eq!(
            result.stops, 0,
            "synthesized auto-repeat releases must not stop recording mid-burst"
        );
        assert_eq!(
            result.stage,
            SimStage::Recording,
            "recording must remain active across the entire auto-repeat burst"
        );
    }

    /// Complements the burst test: once the key is genuinely released and the
    /// grace window elapses with no re-press, recording stops exactly once. This
    /// proves the debounce only coalesces synthesized releases and does not wedge
    /// the coordinator or swallow the real key-up.
    #[test]
    fn genuine_release_after_grace_stops_recording_once() {
        let mut events = autorepeat_burst();
        events.push(Ev::Release); // genuine key-up
        events.push(Ev::Grace); // grace window elapses, no cancelling press
        let result = simulate(&events);
        assert_eq!(result.starts, 1, "recording should start exactly once");
        assert_eq!(
            result.stops, 1,
            "a genuine release should stop recording exactly once"
        );
        assert_eq!(result.stage, SimStage::Processing);
    }
}
