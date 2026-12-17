//! Every Fn tap timing, in milliseconds. Change the numbers here only; the
//! tests are written relative to them.
//!
//! Gaps are measured from letting go of one tap to pressing the next, so the
//! time a key is held down does not count.

use std::time::Duration;

/// Tap 1 to tap 2: longest gap that still counts as a double tap.
pub(super) const DOUBLE_TAP_GAP: Duration = Duration::from_millis(350);

/// Tap 2 to tap 3: longest gap that still counts as a triple tap. With
/// English + Bangla selected, English starts this long after the second tap.
pub(super) const TRIPLE_TAP_GAP: Duration = Duration::from_millis(200);

/// Longest press that counts as a tap rather than a hold.
pub(super) const MAX_TAP_HOLD: Duration = Duration::from_millis(300);

/// After taps start a recording, ignore a stop tap for this long, so an extra
/// tap does not end it immediately.
pub(crate) const IGNORE_STOP_AFTER_START: Duration = Duration::from_millis(500);

/// After a tap stops a recording, ignore a start for this long, so stopping
/// with two or three taps does not begin another recording.
pub(crate) const IGNORE_START_AFTER_STOP: Duration = Duration::from_millis(900);
