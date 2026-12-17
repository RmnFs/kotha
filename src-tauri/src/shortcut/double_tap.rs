//! Hands-free recording with the Fn (Globe) key.
//!
//! Two quick, clean Fn taps start a recording and one clean tap stops it. The
//! `double_tap_fn` setting selects the route, and can give three taps a route
//! of their own. All timings are in `tap_timing.rs`. This is separate from ordinary
//! bindings because `HotkeyManager` reports only matching hotkeys, so it
//! cannot tell a clean Fn tap from Fn+Delete or Fn+Arrow. A dedicated
//! observe-only `KeyboardListener` sees the other keys as well; it never
//! blocks or logs them.
//!
//! macOS only: other platforms handle Fn in firmware and never report it.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use handy_keys::{KeyEvent, KeyboardListener, Modifiers};
use log::{debug, info, warn};
use tauri::{AppHandle, Manager};

use super::tap_timing::{DOUBLE_TAP_GAP, MAX_TAP_HOLD, TRIPLE_TAP_GAP};
use crate::settings::{get_settings, AppSettings, DoubleTapFn, KeyboardImplementation};
use crate::TranscriptionCoordinator;

/// How often the listener thread checks whether it should stop.
const STOP_POLL_INTERVAL: Duration = Duration::from_millis(100);

const FN_SOURCE: &str = "fn";

/// Set while the user records a new shortcut in settings.
static SUSPENDED: AtomicBool = AtomicBool::new(false);
/// Set when a triple tap has its own route, so a double tap must wait briefly
/// for a possible third tap. Updated by `reconcile`.
static TRIPLE_TAP_ENABLED: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TapGesture {
    /// A clean tap that does not complete a double or triple tap.
    Single,
    /// Two quick clean taps.
    Double,
    /// Three quick clean taps. Reported only when a triple tap has a route.
    Triple,
}

/// Turns raw key events into Fn tap gestures. Time is passed in so the timing
/// rules can be tested without sleeping.
#[derive(Default)]
struct FnTapDetector {
    /// Wait for a possible third tap before reporting a double tap.
    triple_enabled: bool,
    /// When Fn went down, if nothing else has been pressed since.
    pressed_at: Option<Instant>,
    /// Clean taps completed in the current sequence, and when the last ended.
    taps: u8,
    last_tap_at: Option<Instant>,
}

impl FnTapDetector {
    fn on_event(&mut self, event: &KeyEvent, now: Instant) -> Option<TapGesture> {
        // A waiting double tap may have run out of time before this event. It
        // clears the sequence, so at most one of these reports a gesture.
        let expired = self.poll(now);
        expired.or(self.handle(event, now))
    }

    /// Report a waiting double tap once a third tap is no longer possible.
    fn poll(&mut self, now: Instant) -> Option<TapGesture> {
        (now > self.deadline()?)
            .then(|| self.finish_sequence())
            .flatten()
    }

    /// When a waiting double tap must be reported, if one is waiting.
    fn deadline(&self) -> Option<Instant> {
        if self.taps != 2 {
            return None;
        }
        match self.pressed_at {
            Some(pressed_at) => Some(pressed_at + MAX_TAP_HOLD),
            None => self.last_tap_at.map(|last| last + TRIPLE_TAP_GAP),
        }
    }

    fn handle(&mut self, event: &KeyEvent, now: Instant) -> Option<TapGesture> {
        if event.changed_modifier != Some(Modifiers::FN) {
            // Another key, mouse button, or modifier went down: Fn is being
            // used in a combination, or the user is typing between taps.
            // Releases are ignored because their press was already seen.
            return event.is_key_down.then(|| self.finish_sequence()).flatten();
        }

        // Read the state from the OS flags rather than `is_key_down`, which the
        // library toggles and which would stay inverted after a missed event.
        if event.modifiers.contains(Modifiers::FN) {
            if event.modifiers != Modifiers::FN {
                return self.finish_sequence();
            }
            let too_late = self
                .last_tap_at
                .is_some_and(|last| now.duration_since(last) > DOUBLE_TAP_GAP);
            // `poll` has already applied the shorter limit for a third tap.
            if self.taps == 1 && too_late {
                self.reset();
            }
            self.pressed_at = Some(now);
            return None;
        }

        let pressed_at = self.pressed_at.take()?;
        if now.duration_since(pressed_at) > MAX_TAP_HOLD {
            return self.finish_sequence();
        }

        self.taps += 1;
        self.last_tap_at = Some(now);
        match self.taps {
            1 => Some(TapGesture::Single),
            2 if self.triple_enabled => None,
            2 => {
                self.reset();
                Some(TapGesture::Double)
            }
            _ => {
                self.reset();
                Some(TapGesture::Triple)
            }
        }
    }

    /// End the sequence, reporting a double tap that was waiting for a third.
    fn finish_sequence(&mut self) -> Option<TapGesture> {
        let waiting = self.taps == 2;
        self.reset();
        waiting.then_some(TapGesture::Double)
    }

    fn reset(&mut self) {
        self.pressed_at = None;
        self.taps = 0;
        self.last_tap_at = None;
    }
}

struct RunningListener {
    stop: Arc<AtomicBool>,
    thread: JoinHandle<()>,
}

/// The listener thread, present only while the feature is in use.
#[derive(Default)]
pub struct DoubleTapState(Mutex<Option<RunningListener>>);

fn should_listen(settings: &AppSettings) -> bool {
    cfg!(target_os = "macos")
        && settings.keyboard_implementation == KeyboardImplementation::HandyKeys
        && settings.double_tap_fn != DoubleTapFn::Off
}

/// Start or stop the listener to match the current settings.
pub fn reconcile(app: &AppHandle) -> Result<(), String> {
    let state = app.state::<DoubleTapState>();
    let mut running = state
        .0
        .lock()
        .map_err(|_| "Failed to lock the Fn tap listener")?;

    let settings = get_settings(app);
    TRIPLE_TAP_ENABLED.store(
        settings.double_tap_fn.triple_tap_binding().is_some(),
        Ordering::SeqCst,
    );

    if !should_listen(&settings) {
        if let Some(listener) = running.take() {
            listener.stop.store(true, Ordering::SeqCst);
        }
        return Ok(());
    }

    // A finished thread means its event tap died, so start a new one.
    if running
        .as_ref()
        .is_some_and(|listener| !listener.thread.is_finished())
    {
        return Ok(());
    }

    let listener =
        KeyboardListener::new().map_err(|e| format!("Failed to listen for the Fn key: {e}"))?;
    let stop = Arc::new(AtomicBool::new(false));
    let thread_stop = Arc::clone(&stop);
    let thread_app = app.clone();
    let thread = thread::spawn(move || listen(thread_app, listener, thread_stop));
    *running = Some(RunningListener { stop, thread });
    Ok(())
}

/// Ignore taps while a shortcut is being recorded in settings.
pub(super) fn set_suspended(suspended: bool) {
    SUSPENDED.store(suspended, Ordering::SeqCst);
}

fn listen(app: AppHandle, listener: KeyboardListener, stop: Arc<AtomicBool>) {
    info!("Fn tap listener started");
    let mut detector = FnTapDetector::default();

    while !stop.load(Ordering::SeqCst) {
        detector.triple_enabled = TRIPLE_TAP_ENABLED.load(Ordering::SeqCst);

        // Wake up in time to report a double tap that is waiting for a third.
        let timeout = detector.deadline().map_or(STOP_POLL_INTERVAL, |deadline| {
            (deadline + Duration::from_millis(1))
                .saturating_duration_since(Instant::now())
                .min(STOP_POLL_INTERVAL)
        });
        let gesture = match listener.recv_timeout(timeout) {
            Ok(event) => detector.on_event(&event, Instant::now()),
            Err(handy_keys::Error::Timeout) => detector.poll(Instant::now()),
            Err(e) => {
                warn!("Fn tap listener ended: {e}");
                return;
            }
        };

        if SUSPENDED.load(Ordering::SeqCst) || stop.load(Ordering::SeqCst) {
            detector.reset();
            continue;
        }
        if let Some(gesture) = gesture {
            dispatch(&app, gesture);
        }
    }
    info!("Fn tap listener stopped");
}

fn dispatch(app: &AppHandle, gesture: TapGesture) {
    let routes = get_settings(app).double_tap_fn;
    let binding_id = match gesture {
        // A single tap only stops a recording, so it needs no route.
        TapGesture::Single => None,
        TapGesture::Double => routes.double_tap_binding(),
        TapGesture::Triple => routes.triple_tap_binding(),
    };
    debug!("Fn tap gesture: {gesture:?}");
    if let Some(coordinator) = app.try_state::<TranscriptionCoordinator>() {
        coordinator.send_tap(binding_id, FN_SOURCE, gesture);
    } else {
        warn!("TranscriptionCoordinator is not initialized");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use handy_keys::Key;

    const TAP: Duration = Duration::from_millis(80);
    const STEP: Duration = Duration::from_millis(1);

    /// Feeds events on a simulated clock. Tests use the timing constants, so
    /// changing a number in `tap_timing.rs` does not break them.
    struct Sim {
        detector: FnTapDetector,
        now: Instant,
    }

    impl Sim {
        fn new(triple_enabled: bool) -> Self {
            Self {
                detector: FnTapDetector {
                    triple_enabled,
                    ..Default::default()
                },
                now: Instant::now(),
            }
        }

        fn wait(&mut self, duration: Duration) -> &mut Self {
            self.now += duration;
            self
        }

        fn poll(&mut self) -> Option<TapGesture> {
            self.detector.poll(self.now)
        }

        fn send(&mut self, event: KeyEvent) -> Option<TapGesture> {
            self.detector.on_event(&event, self.now)
        }

        fn fn_down(&mut self) -> Option<TapGesture> {
            self.send(modifier(Modifiers::FN, Modifiers::FN, true))
        }

        fn fn_up(&mut self) -> Option<TapGesture> {
            self.send(modifier(Modifiers::empty(), Modifiers::FN, false))
        }

        /// A short clean tap; returns what its release reports.
        fn tap(&mut self) -> Option<TapGesture> {
            assert_eq!(self.fn_down(), None);
            self.wait(TAP).fn_up()
        }
    }

    fn modifier(modifiers: Modifiers, changed: Modifiers, is_key_down: bool) -> KeyEvent {
        KeyEvent {
            modifiers,
            key: None,
            is_key_down,
            changed_modifier: Some(changed),
        }
    }

    fn key(modifiers: Modifiers, key: Key, is_key_down: bool) -> KeyEvent {
        KeyEvent {
            modifiers,
            key: Some(key),
            is_key_down,
            changed_modifier: None,
        }
    }

    #[test]
    fn double_tap_reports_at_once_when_triple_is_off() {
        let mut sim = Sim::new(false);
        assert_eq!(sim.tap(), Some(TapGesture::Single));
        assert_eq!(sim.wait(DOUBLE_TAP_GAP).tap(), Some(TapGesture::Double));
        // An extra quick tap never becomes a triple tap.
        assert_eq!(sim.wait(TAP).tap(), Some(TapGesture::Single));
    }

    #[test]
    fn slow_taps_are_separate_single_taps() {
        for triple_enabled in [false, true] {
            let mut sim = Sim::new(triple_enabled);
            assert_eq!(sim.tap(), Some(TapGesture::Single));
            sim.wait(DOUBLE_TAP_GAP + STEP);
            assert_eq!(sim.tap(), Some(TapGesture::Single));
        }
    }

    #[test]
    fn three_quick_taps_are_only_a_triple_tap() {
        let mut sim = Sim::new(true);
        assert_eq!(sim.tap(), Some(TapGesture::Single));
        assert_eq!(sim.wait(DOUBLE_TAP_GAP).tap(), None);
        sim.wait(TRIPLE_TAP_GAP);
        assert_eq!(sim.poll(), None);
        assert_eq!(sim.tap(), Some(TapGesture::Triple));
        assert_eq!(sim.wait(Duration::from_secs(1)).poll(), None);
    }

    #[test]
    fn double_tap_reports_once_after_the_wait_when_triple_is_on() {
        let mut sim = Sim::new(true);
        sim.tap();
        assert_eq!(sim.wait(TAP).tap(), None);
        assert_eq!(sim.wait(TRIPLE_TAP_GAP).poll(), None);
        assert_eq!(sim.wait(STEP).poll(), Some(TapGesture::Double));
        assert_eq!(sim.wait(STEP).poll(), None);
    }

    #[test]
    fn late_third_tap_reports_the_double_tap_then_counts_as_new() {
        let mut sim = Sim::new(true);
        sim.tap();
        sim.wait(TAP).tap();
        // The press arrives before the listener thread had a chance to poll.
        sim.wait(TRIPLE_TAP_GAP + STEP);
        assert_eq!(sim.fn_down(), Some(TapGesture::Double));
        assert_eq!(sim.wait(TAP).fn_up(), Some(TapGesture::Single));
    }

    #[test]
    fn unusable_third_press_still_reports_the_double_tap_once() {
        // Held too long.
        let mut sim = Sim::new(true);
        sim.tap();
        sim.wait(TAP).tap();
        assert_eq!(sim.wait(TAP).fn_down(), None);
        assert_eq!(
            sim.wait(MAX_TAP_HOLD + STEP).poll(),
            Some(TapGesture::Double)
        );
        assert_eq!(sim.wait(TAP).fn_up(), None);

        // Used in a combination.
        let mut sim = Sim::new(true);
        sim.tap();
        sim.wait(TAP).tap();
        assert_eq!(sim.wait(TAP).fn_down(), None);
        assert_eq!(
            sim.send(key(Modifiers::FN, Key::Delete, true)),
            Some(TapGesture::Double)
        );
        assert_eq!(sim.wait(STEP).fn_up(), None);
    }

    #[test]
    fn holding_fn_is_not_a_tap() {
        let mut sim = Sim::new(false);
        sim.fn_down();
        assert_eq!(sim.wait(MAX_TAP_HOLD + STEP).fn_up(), None);
        assert_eq!(sim.wait(TAP).tap(), Some(TapGesture::Single));
    }

    #[test]
    fn fn_combinations_are_not_taps() {
        for other in [Key::Delete, Key::MouseLeft] {
            let mut sim = Sim::new(true);
            sim.fn_down();
            assert_eq!(sim.send(key(Modifiers::FN, other, true)), None);
            assert_eq!(sim.send(key(Modifiers::FN, other, false)), None);
            assert_eq!(sim.wait(TAP).fn_up(), None);
        }
    }

    #[test]
    fn typing_between_taps_breaks_the_sequence() {
        let mut sim = Sim::new(true);
        assert_eq!(sim.tap(), Some(TapGesture::Single));
        sim.send(key(Modifiers::empty(), Key::A, true));
        sim.send(key(Modifiers::empty(), Key::A, false));
        assert_eq!(sim.wait(TAP).tap(), Some(TapGesture::Single));
    }

    #[test]
    fn releasing_an_earlier_key_does_not_break_a_tap() {
        let mut sim = Sim::new(false);
        sim.send(key(Modifiers::empty(), Key::A, true));
        sim.fn_down();
        sim.send(key(Modifiers::FN, Key::A, false));
        assert_eq!(sim.wait(TAP).fn_up(), Some(TapGesture::Single));
    }

    #[test]
    fn fn_with_another_modifier_is_not_a_tap() {
        let option_fn = Modifiers::OPT_LEFT | Modifiers::FN;

        // Option already held when Fn goes down.
        let mut sim = Sim::new(false);
        sim.send(modifier(Modifiers::OPT_LEFT, Modifiers::OPT_LEFT, true));
        sim.send(modifier(option_fn, Modifiers::FN, true));
        sim.wait(TAP);
        assert_eq!(
            sim.send(modifier(Modifiers::OPT_LEFT, Modifiers::FN, false)),
            None
        );

        // Option pressed while Fn is held.
        let mut sim = Sim::new(false);
        sim.fn_down();
        sim.send(modifier(option_fn, Modifiers::OPT_LEFT, true));
        assert_eq!(sim.wait(TAP).fn_up(), None);
    }

    #[test]
    fn arrow_keys_that_carry_the_fn_flag_are_not_taps() {
        // macOS sets the Fn flag on arrow keys even when Fn is not held.
        let mut sim = Sim::new(true);
        for is_key_down in [true, false] {
            let event = key(Modifiers::FN, Key::LeftArrow, is_key_down);
            assert_eq!(sim.send(event), None);
        }
    }

    #[test]
    fn inverted_key_down_flag_is_ignored() {
        // The library's toggle can be wrong after a missed event; the modifier
        // set is the source of truth.
        let mut sim = Sim::new(false);
        sim.send(modifier(Modifiers::FN, Modifiers::FN, false));
        sim.wait(TAP);
        assert_eq!(
            sim.send(modifier(Modifiers::empty(), Modifiers::FN, true)),
            Some(TapGesture::Single)
        );
    }
}
