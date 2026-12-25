//! The two languages Kotha records, and how long a recording may be in each.

use crate::audio_toolkit::constants::WHISPER_SAMPLE_RATE;
use std::time::Duration;

/// The longest English recording. To change it, edit only this number and run
/// the app once in debug mode, which passes it on to the interface.
pub(crate) const MAX_ENGLISH_MINUTES: u32 = 5;
const MAX_BANGLA_MINUTES: u32 = 2;

/// Which language a recording is in. The pill shows it as EN or BN.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum SpeechLanguage {
    #[serde(rename = "en")]
    English,
    #[serde(rename = "bn")]
    Bangla,
}

impl SpeechLanguage {
    pub(crate) const fn code(self) -> &'static str {
        match self {
            Self::English => "en",
            Self::Bangla => "bn",
        }
    }

    const fn max_seconds(self) -> u32 {
        60 * match self {
            Self::English => MAX_ENGLISH_MINUTES,
            Self::Bangla => MAX_BANGLA_MINUTES,
        }
    }

    /// Recording stops by itself after this long.
    pub(crate) const fn max_recording(self) -> Duration {
        Duration::from_secs(self.max_seconds() as u64)
    }

    /// The same limit, in recorder samples.
    pub(crate) const fn max_samples(self) -> usize {
        (self.max_seconds() * WHISPER_SAMPLE_RATE) as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_interface_names_the_same_english_limit() {
        // Fails after changing the limit without running the app in debug mode.
        let line = format!("export const MAX_ENGLISH_MINUTES = {MAX_ENGLISH_MINUTES} as const");
        assert!(include_str!("../../src/bindings.ts").contains(&line));
    }

    #[test]
    fn samples_and_time_describe_the_same_limit() {
        for language in [SpeechLanguage::English, SpeechLanguage::Bangla] {
            assert_eq!(
                language.max_samples() as u64,
                language.max_recording().as_secs() * u64::from(WHISPER_SAMPLE_RATE)
            );
        }
        assert_eq!(SpeechLanguage::Bangla.max_recording().as_secs(), 120);
    }
}
