//! Hands-free recording with the Fn (Globe) key.
//!
//! Two quick, clean Fn taps start a recording and one clean tap stops it. The
//! `double_tap_fn` setting selects the route. This is separate from ordinary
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

use crate::settings::{get_settings, AppSettings, KeyboardImplementation};
use crate::TranscriptionCoordinator;

/// Longest Fn press that still counts as a tap rather than a hold.
const MAX_TAP_HOLD: Duration = Duration::from_millis(300);
/// Longest pause between releasing the first tap and pressing the second.
const MAX_TAP_GAP: Duration = Duration::from_millis(350);
/// How often the listener thread checks whether it should stop.
const STOP_POLL_INTERVAL: Duration = Duration::from_millis(100);

const FN_SOURCE: &str = "fn";

/// Set while the user records a new shortcut in settings.
static SUSPENDED: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TapGesture {
    /// A clean tap that does not complete a double tap.
    Single,
    /// The second of two quick clean taps.
    Double,
}

/// Turns raw key events into Fn tap gestures. Time is passed in so the timing
/// rules can be tested without sleeping.
#[derive(Default)]
struct FnTapDetector {
    /// When Fn went down, if nothing else has been pressed since.
    pressed_at: Option<Instant>,
    /// When the previous clean tap ended, if nothing else has been pressed since.
    last_tap_at: Option<Instant>,
}

impl FnTapDetector {
    fn on_event(&mut self, event: &KeyEvent, now: Instant) -> Option<TapGesture> {
        if event.changed_modifier != Some(Modifiers::FN) {
            // Another key, mouse button, or modifier went down: Fn is being
            // used in a combination, or the user is typing between taps.
            // Releases are ignored because their press was already seen.
            if event.is_key_down {
                self.reset();
            }
            return None;
        }

        // Read the state from the OS flags rather than `is_key_down`, which the
        // library toggles and which would stay inverted after a missed event.
        if event.modifiers.contains(Modifiers::FN) {
            if event.modifiers == Modifiers::FN {
                self.pressed_at = Some(now);
            } else {
                self.reset();
            }
            return None;
        }

        let pressed_at = self.pressed_at.take()?;
        if now.duration_since(pressed_at) > MAX_TAP_HOLD {
            self.reset();
            return None;
        }

        let completes_double = self
            .last_tap_at
            .take()
            .is_some_and(|last| pressed_at.duration_since(last) <= MAX_TAP_GAP);
        if completes_double {
            Some(TapGesture::Double)
        } else {
            self.last_tap_at = Some(now);
            Some(TapGesture::Single)
        }
    }

    fn reset(&mut self) {
        self.pressed_at = None;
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
        && settings.double_tap_fn.binding_id().is_some()
}

/// Start or stop the listener to match the current settings.
pub fn reconcile(app: &AppHandle) -> Result<(), String> {
    let state = app.state::<DoubleTapState>();
    let mut running = state
        .0
        .lock()
        .map_err(|_| "Failed to lock the Fn tap listener")?;

    if !should_listen(&get_settings(app)) {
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
        let event = match listener.recv_timeout(STOP_POLL_INTERVAL) {
            Ok(event) => event,
            Err(handy_keys::Error::Timeout) => continue,
            Err(e) => {
                warn!("Fn tap listener ended: {e}");
                return;
            }
        };

        let gesture = detector.on_event(&event, Instant::now());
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
    let Some(binding_id) = get_settings(app).double_tap_fn.binding_id() else {
        return;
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

    /// Feeds events at chosen millisecond offsets.
    struct Sim {
        detector: FnTapDetector,
        origin: Instant,
    }

    impl Sim {
        fn new() -> Self {
            Self {
                detector: FnTapDetector::default(),
                origin: Instant::now(),
            }
        }

        fn send(&mut self, at_ms: u64, event: KeyEvent) -> Option<TapGesture> {
            self.detector
                .on_event(&event, self.origin + Duration::from_millis(at_ms))
        }

        fn fn_down(&mut self, at_ms: u64) -> Option<TapGesture> {
            self.send(at_ms, modifier(Modifiers::FN, Modifiers::FN, true))
        }

        fn fn_up(&mut self, at_ms: u64) -> Option<TapGesture> {
            self.send(at_ms, modifier(Modifiers::empty(), Modifiers::FN, false))
        }

        /// An 80 ms tap starting at `at_ms`.
        fn tap(&mut self, at_ms: u64) -> Option<TapGesture> {
            assert_eq!(self.fn_down(at_ms), None);
            self.fn_up(at_ms + 80)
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
    fn two_quick_taps_are_a_double_tap() {
        let mut sim = Sim::new();
        assert_eq!(sim.tap(0), Some(TapGesture::Single));
        assert_eq!(sim.tap(200), Some(TapGesture::Double));
    }

    #[test]
    fn slow_taps_are_separate_single_taps() {
        let mut sim = Sim::new();
        assert_eq!(sim.tap(0), Some(TapGesture::Single));
        assert_eq!(sim.tap(500), Some(TapGesture::Single));
        // The second tap can still begin a new pair.
        assert_eq!(sim.tap(700), Some(TapGesture::Double));
    }

    #[test]
    fn third_quick_tap_does_not_reuse_the_second() {
        let mut sim = Sim::new();
        sim.tap(0);
        assert_eq!(sim.tap(200), Some(TapGesture::Double));
        assert_eq!(sim.tap(400), Some(TapGesture::Single));
    }

    #[test]
    fn holding_fn_is_not_a_tap() {
        let mut sim = Sim::new();
        sim.fn_down(0);
        assert_eq!(sim.fn_up(600), None);
        assert_eq!(sim.tap(700), Some(TapGesture::Single));
    }

    #[test]
    fn fn_combinations_are_not_taps() {
        let mut sim = Sim::new();
        sim.fn_down(0);
        sim.send(30, key(Modifiers::FN, Key::Delete, true));
        sim.send(60, key(Modifiers::FN, Key::Delete, false));
        assert_eq!(sim.fn_up(90), None);

        sim.fn_down(200);
        sim.send(230, key(Modifiers::FN, Key::MouseLeft, true));
        assert_eq!(sim.fn_up(260), None);
    }

    #[test]
    fn typing_between_taps_breaks_the_pair() {
        let mut sim = Sim::new();
        assert_eq!(sim.tap(0), Some(TapGesture::Single));
        sim.send(120, key(Modifiers::empty(), Key::A, true));
        sim.send(140, key(Modifiers::empty(), Key::A, false));
        assert_eq!(sim.tap(200), Some(TapGesture::Single));
    }

    #[test]
    fn releasing_an_earlier_key_does_not_break_a_tap() {
        let mut sim = Sim::new();
        sim.send(0, key(Modifiers::empty(), Key::A, true));
        sim.fn_down(20);
        sim.send(40, key(Modifiers::FN, Key::A, false));
        assert_eq!(sim.fn_up(90), Some(TapGesture::Single));
    }

    #[test]
    fn fn_with_another_modifier_is_not_a_tap() {
        let mut sim = Sim::new();
        // Option already held when Fn goes down.
        sim.send(0, modifier(Modifiers::OPT_LEFT, Modifiers::OPT_LEFT, true));
        sim.send(
            50,
            modifier(Modifiers::OPT_LEFT | Modifiers::FN, Modifiers::FN, true),
        );
        assert_eq!(
            sim.send(100, modifier(Modifiers::OPT_LEFT, Modifiers::FN, false)),
            None
        );

        // Option pressed while Fn is held.
        sim.fn_down(300);
        sim.send(
            330,
            modifier(
                Modifiers::OPT_LEFT | Modifiers::FN,
                Modifiers::OPT_LEFT,
                true,
            ),
        );
        assert_eq!(sim.fn_up(380), None);
    }

    #[test]
    fn arrow_keys_that_carry_the_fn_flag_are_not_taps() {
        // macOS sets the Fn flag on arrow keys even when Fn is not held.
        let mut sim = Sim::new();
        assert_eq!(sim.send(0, key(Modifiers::FN, Key::LeftArrow, true)), None);
        assert_eq!(
            sim.send(50, key(Modifiers::FN, Key::LeftArrow, false)),
            None
        );
    }

    #[test]
    fn inverted_key_down_flag_is_ignored() {
        // The library's toggle can be wrong after a missed event; the modifier
        // set is the source of truth.
        let mut sim = Sim::new();
        sim.send(0, modifier(Modifiers::FN, Modifiers::FN, false));
        assert_eq!(
            sim.send(80, modifier(Modifiers::empty(), Modifiers::FN, true)),
            Some(TapGesture::Single)
        );
    }
}
