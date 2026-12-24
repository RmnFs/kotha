//! Loudness of a recording: splits a long one at quiet points, and recognizes
//! one without any speech.
//!
//! Flex loses words from long audio without an error, so it only ever receives
//! pieces of a limited length. Each cut goes where the speaker is quietest, to
//! avoid cutting through a word.

use crate::audio_toolkit::constants::WHISPER_SAMPLE_RATE;
use std::ops::Range;

const SAMPLE_RATE: usize = WHISPER_SAMPLE_RATE as usize;
/// Loudness is compared over this much audio, about the length of a short pause.
const WINDOW: usize = SAMPLE_RATE / 5;
const STEP: usize = SAMPLE_RATE / 50;
/// The last piece is never shorter than this, because a model has little to go
/// on in a fragment.
const MIN_TAIL: usize = SAMPLE_RATE * 5;

/// Nothing this quiet can be speech. In 36 real recordings the loudest part was
/// never below 0.013, and the pauses were around 0.0002.
const SILENCE_RMS: f32 = 0.002;

/// Whether there is no sound loud enough to be speech. The Flex models invent
/// a few words for silence, so they must not be asked.
pub(crate) fn is_silent(samples: &[f32]) -> bool {
    samples
        .chunks(WINDOW)
        .all(|window| energy(window) <= SILENCE_RMS * SILENCE_RMS * window.len() as f32)
}

fn energy(samples: &[f32]) -> f32 {
    samples.iter().map(|sample| sample * sample).sum()
}

/// Ranges that cover `samples` exactly, in order, none longer than
/// `max_seconds`.
pub(crate) fn split_at_quiet_points(samples: &[f32], max_seconds: usize) -> Vec<Range<usize>> {
    let max = max_seconds * SAMPLE_RATE;
    let mut pieces = Vec::new();
    let mut start = 0;
    while samples.len() - start > max {
        // Leave enough for the last piece, and do not cut so early that the
        // recording ends up in many small ones.
        let latest = max.min(samples.len() - start - MIN_TAIL);
        let earliest = (max / 2).min(latest);
        let cut = quietest_point(samples, start + earliest..start + latest);
        pieces.push(start..cut);
        start = cut;
    }
    pieces.push(start..samples.len());
    pieces
}

/// Middle of the quietest window in `range`. Of equally quiet ones the latest
/// wins, which keeps the number of pieces low.
fn quietest_point(samples: &[f32], range: Range<usize>) -> usize {
    if range.len() <= WINDOW {
        return range.end;
    }
    let mut best = (f32::INFINITY, range.end);
    for window_start in (range.start..=range.end - WINDOW).step_by(STEP) {
        let energy = energy(&samples[window_start..window_start + WINDOW]);
        if energy <= best.0 {
            best = (energy, window_start + WINDOW / 2);
        }
    }
    best.1
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seconds(count: f32) -> usize {
        (count * SAMPLE_RATE as f32) as usize
    }

    /// Speech-like noise with silence at the given `(start, end)` seconds.
    fn speech(length: f32, pauses: &[(f32, f32)]) -> Vec<f32> {
        let mut samples: Vec<f32> = (0..seconds(length))
            .map(|i| if i % 7 < 3 { 0.3 } else { -0.3 })
            .collect();
        for &(from, to) in pauses {
            samples[seconds(from)..seconds(to)].fill(0.0);
        }
        samples
    }

    fn assert_covers(samples: &[f32], pieces: &[Range<usize>], max_seconds: usize) {
        assert_eq!(pieces.first().unwrap().start, 0);
        assert_eq!(pieces.last().unwrap().end, samples.len());
        for pair in pieces.windows(2) {
            assert_eq!(pair[0].end, pair[1].start, "no audio lost or repeated");
        }
        for piece in pieces {
            assert!(piece.len() <= max_seconds * SAMPLE_RATE, "{piece:?}");
        }
    }

    #[test]
    fn only_recordings_without_speech_are_silent() {
        assert!(is_silent(&[]));
        assert!(is_silent(&vec![0.0; seconds(3.0)]));
        // Room noise, several times louder than in the measured recordings.
        assert!(is_silent(&vec![0.001; seconds(3.0)]));

        // Half the level of the quietest real speech, for a single word.
        let mut one_quiet_word = vec![0.0002; seconds(10.0)];
        one_quiet_word[seconds(4.0)..seconds(4.4)].fill(0.0065);
        assert!(!is_silent(&one_quiet_word));
        assert!(!is_silent(&speech(1.0, &[])));
    }

    #[test]
    fn short_recordings_stay_whole() {
        for length in [0.0, 0.5, 29.9, 30.0] {
            let samples = speech(length, &[]);
            assert_eq!(split_at_quiet_points(&samples, 30), [0..samples.len()]);
        }
    }

    #[test]
    fn cuts_fall_inside_pauses() {
        let samples = speech(50.0, &[(21.0, 21.6), (40.0, 40.5)]);
        let pieces = split_at_quiet_points(&samples, 30);
        assert_covers(&samples, &pieces, 30);
        assert_eq!(pieces.len(), 2);
        assert!((seconds(21.0)..seconds(21.6)).contains(&pieces[0].end));
    }

    #[test]
    fn a_two_minute_recording_is_covered_without_gaps() {
        let pauses: Vec<_> = (1..12)
            .map(|i| (i as f32 * 9.7, i as f32 * 9.7 + 0.4))
            .collect();
        let samples = speech(120.0, &pauses);
        let pieces = split_at_quiet_points(&samples, 30);
        assert_covers(&samples, &pieces, 30);
        assert!(pieces.len() <= 8);
        for piece in &pieces[..pieces.len() - 1] {
            assert_eq!(samples[piece.end], 0.0, "cut during speech");
        }
    }

    #[test]
    fn speech_without_pauses_is_still_split() {
        let samples = speech(95.0, &[]);
        assert_covers(&samples, &split_at_quiet_points(&samples, 30), 30);
    }

    #[test]
    fn the_last_piece_is_never_a_fragment() {
        for tenths in (301..=700).step_by(19) {
            let samples = speech(tenths as f32 / 10.0, &[]);
            let pieces = split_at_quiet_points(&samples, 30);
            assert_covers(&samples, &pieces, 30);
            assert!(pieces.last().unwrap().len() >= MIN_TAIL, "{tenths}");
        }
    }
}
