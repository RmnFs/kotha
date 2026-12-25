//! Provider-neutral contracts for transcribing online.
//!
//! Written for Bangla, hence the names. English uses it too when the user
//! chooses an online service; [`RecordedAudio::language`] says which it is.
//!
//! The recording/action layer deals only in [`RecordedAudio`] and
//! [`BanglaTranscript`]. Provider wire formats, authentication, response
//! parsing, and provider-specific errors belong in their own adapter module.
//! This keeps local transcription fully separate and makes a future provider
//! addition a contained change.
//!
//! The batch provider boundary lives here; the optional live route is owned by
//! [`streaming`] and its provider-specific WebSocket adapter. Both routes
//! produce the same validated [`BanglaTranscript`] before the action can invoke
//! Romanization or paste anything.
//!
//! Do not log audio samples, transcript text, API keys, or configured endpoint
//! URLs from this module or an adapter. Those values are private user data.

mod deepgram;
mod deepgram_streaming;
mod openai;
mod streaming;

pub(crate) use streaming::BanglaStreamingManager;

use crate::audio_toolkit::constants::WHISPER_SAMPLE_RATE;
use crate::settings::{
    AppSettings, DEEPGRAM_BANGLA_STT_PROVIDER_ID, OPENAI_BANGLA_STT_PROVIDER_ID,
};
use crate::speech_language::SpeechLanguage;
use reqwest::Url;
use std::fmt;
use std::future::Future;
use std::net::IpAddr;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

/// How long to wait for a connection. The whole request has its own limit.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// OpenAI takes files up to 25 MB. A WAV has two bytes for each sample.
const MAX_UPLOAD_BYTES: usize = 25_000_000;
const _: () = assert!(
    44 + 2 * SpeechLanguage::English.max_samples() <= MAX_UPLOAD_BYTES,
    "OpenAI refuses recordings this long, so the English limit must be lower"
);

/// A completed capture ready for a batch provider. The recorder guarantees
/// 16 kHz mono samples; the provider owns its transport encoding.
#[derive(Debug, Clone)]
pub(crate) struct RecordedAudio {
    pub samples: Vec<f32>,
    pub sample_rate: u32,
    pub channels: u16,
    pub language: SpeechLanguage,
}

impl RecordedAudio {
    pub(crate) fn from_recorder(
        samples: Vec<f32>,
        language: SpeechLanguage,
    ) -> Result<Self, BanglaSttError> {
        if samples.is_empty() {
            return Err(BanglaSttError::EmptyAudio);
        }
        if samples.len() > language.max_samples() {
            return Err(BanglaSttError::AudioTooLong);
        }

        Ok(Self {
            samples,
            sample_rate: WHISPER_SAMPLE_RATE,
            channels: 1,
            language,
        })
    }

    /// How long sending the recording and getting the text may take. Longer
    /// recordings are bigger to send and take the service longer.
    fn request_timeout(&self) -> Duration {
        let length = Duration::from_secs(self.samples.len() as u64 / u64::from(self.sample_rate));
        Duration::from_secs(15) + length / 4
    }
}

/// Provider-independent, validated final result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BanglaTranscript {
    pub text: String,
}

impl BanglaTranscript {
    pub(crate) fn new(text: String) -> Result<Self, BanglaSttError> {
        let text = text.trim().to_string();
        if text.is_empty() {
            return Err(BanglaSttError::EmptyTranscript);
        }
        Ok(Self { text })
    }
}

/// A pull-based cancellation check shared by the action and a provider. The
/// action also drops the HTTP future promptly, which aborts the in-flight
/// request rather than merely suppressing its eventual result.
#[derive(Clone)]
pub(crate) struct CancellationContext(Arc<dyn Fn() -> bool + Send + Sync>);

impl CancellationContext {
    pub(crate) fn new(check: impl Fn() -> bool + Send + Sync + 'static) -> Self {
        Self(Arc::new(check))
    }

    pub(crate) fn is_cancelled(&self) -> bool {
        (self.0)()
    }
}

/// Why Bangla speech could not be turned into text, online or on this device.
/// Errors deliberately distinguish user-actionable failure classes while
/// keeping provider response bodies and endpoint URLs out of logs and UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BanglaSttError {
    Cancelled,
    MissingConfiguration,
    UnsupportedProvider,
    InvalidConfiguration,
    EmptyAudio,
    AudioTooLong,
    Offline,
    Timeout,
    Authentication,
    RateLimited,
    Provider,
    MalformedResponse,
    EmptyTranscript,
    /// The user has not chosen where Bangla runs.
    NotSetUp,
    /// The chosen on-device model is not downloaded.
    LocalModelMissing,
    LocalModelDownloading {
        percentage: u8,
    },
    /// The on-device model is there but could not be opened.
    LocalModelLoad,
    /// The on-device model failed while transcribing.
    LocalEngine,
}

impl BanglaSttError {
    /// Stable UI event code. The webview localizes this instead of receiving a
    /// raw transport error, which could contain sensitive configuration.
    pub(crate) fn event_code(self) -> &'static str {
        match self {
            Self::Cancelled => "cancelled",
            Self::MissingConfiguration => "missing_configuration",
            Self::UnsupportedProvider => "unsupported_provider",
            Self::InvalidConfiguration => "invalid_configuration",
            Self::EmptyAudio => "empty_audio",
            Self::AudioTooLong => "audio_too_long",
            Self::Offline => "offline",
            Self::Timeout => "timeout",
            Self::Authentication => "authentication",
            Self::RateLimited => "rate_limited",
            Self::Provider => "provider",
            Self::MalformedResponse => "malformed_response",
            Self::EmptyTranscript => "empty_transcript",
            Self::NotSetUp => "not_set_up",
            Self::LocalModelMissing => "local_model_missing",
            Self::LocalModelDownloading { .. } => "local_model_downloading",
            Self::LocalModelLoad => "local_model_load",
            Self::LocalEngine => "local_engine",
        }
    }
}

impl fmt::Display for BanglaSttError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.event_code())
    }
}

impl std::error::Error for BanglaSttError {}

type TranscriptionFuture<'a> =
    Pin<Box<dyn Future<Output = Result<BanglaTranscript, BanglaSttError>> + Send + 'a>>;

/// The only interface actions need to know. A provider adapter is responsible
/// for its own WAV/PCM conversion, HTTP protocol, and response shape.
pub(crate) trait BanglaTranscriptionProvider: Send + Sync {
    fn transcribe<'a>(
        &'a self,
        audio: RecordedAudio,
        settings: &'a AppSettings,
        cancellation: CancellationContext,
    ) -> TranscriptionFuture<'a>;
}

/// Encode a recording as an in-memory 16-bit PCM WAV, for every provider.
fn encode_wav(audio: &RecordedAudio) -> Result<Vec<u8>, BanglaSttError> {
    if audio.sample_rate != 16_000 || audio.channels != 1 {
        return Err(BanglaSttError::InvalidConfiguration);
    }

    // A minimal canonical PCM WAV header avoids a temporary file and keeps the
    // provider-specific payload conversion self-contained. The recorder data
    // is always mono 16 kHz, and samples are clamped before i16 conversion.
    let data_len = audio
        .samples
        .len()
        .checked_mul(2)
        .ok_or(BanglaSttError::AudioTooLong)?;
    let riff_len = 36usize
        .checked_add(data_len)
        .ok_or(BanglaSttError::AudioTooLong)?;
    let data_len_u32 = u32::try_from(data_len).map_err(|_| BanglaSttError::AudioTooLong)?;
    let riff_len_u32 = u32::try_from(riff_len).map_err(|_| BanglaSttError::AudioTooLong)?;
    let byte_rate = audio.sample_rate * u32::from(audio.channels) * 2;
    let block_align = audio.channels * 2;
    let mut wav = Vec::with_capacity(44 + data_len);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&riff_len_u32.to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&audio.channels.to_le_bytes());
    wav.extend_from_slice(&audio.sample_rate.to_le_bytes());
    wav.extend_from_slice(&byte_rate.to_le_bytes());
    wav.extend_from_slice(&block_align.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_len_u32.to_le_bytes());
    for sample in &audio.samples {
        let pcm = (sample.clamp(-1.0, 1.0) * i16::MAX as f32).round() as i16;
        wav.extend_from_slice(&pcm.to_le_bytes());
    }
    Ok(wav)
}

/// Check the Deepgram address from settings. The key and the recording must be
/// encrypted on the way, so plain HTTP only works on this computer.
pub(crate) fn parse_endpoint(endpoint: &str) -> Result<Url, BanglaSttError> {
    let url = Url::parse(endpoint.trim()).map_err(|_| BanglaSttError::InvalidConfiguration)?;
    let host = url.host_str().unwrap_or_default();
    let on_this_computer = host == "localhost"
        || host
            .trim_matches(['[', ']'])
            .parse::<IpAddr>()
            .is_ok_and(|address| address.is_loopback());
    match url.scheme() {
        "https" => Ok(url),
        "http" if on_this_computer => Ok(url),
        _ => Err(BanglaSttError::InvalidConfiguration),
    }
}

fn map_request_error(error: reqwest::Error) -> BanglaSttError {
    if error.is_timeout() {
        BanglaSttError::Timeout
    } else if error.is_connect() {
        BanglaSttError::Offline
    } else {
        BanglaSttError::Provider
    }
}

/// Whether the provider and transport selected for `language` have everything a
/// request needs. Reads settings only, so a wrong key is still found after
/// recording.
pub(crate) fn check_stt_setup(
    settings: &AppSettings,
    language: SpeechLanguage,
) -> Result<(), BanglaSttError> {
    match settings.stt_provider_id(language) {
        DEEPGRAM_BANGLA_STT_PROVIDER_ID if settings.streams_audio(language) => {
            deepgram_streaming::DeepgramStreamingConfig::from_settings(settings, language)
                .map(|_| ())
                .map_err(|failure| failure.error)
        }
        DEEPGRAM_BANGLA_STT_PROVIDER_ID => deepgram::request_target(settings, language).map(|_| ()),
        OPENAI_BANGLA_STT_PROVIDER_ID => openai::credentials(settings, language).map(|_| ()),
        _ => Err(BanglaSttError::UnsupportedProvider),
    }
}

/// Send a finished recording to the provider selected for its language. A
/// failure is returned, never retried with another provider or a local model.
pub(crate) async fn transcribe_online(
    audio: RecordedAudio,
    settings: &AppSettings,
    cancellation: CancellationContext,
) -> Result<BanglaTranscript, BanglaSttError> {
    if cancellation.is_cancelled() {
        return Err(BanglaSttError::Cancelled);
    }

    match settings.stt_provider_id(audio.language) {
        DEEPGRAM_BANGLA_STT_PROVIDER_ID => {
            deepgram::DeepgramNova3Provider
                .transcribe(audio, settings, cancellation)
                .await
        }
        OPENAI_BANGLA_STT_PROVIDER_ID => {
            openai::OpenAiTranscribeProvider
                .transcribe(audio, settings, cancellation)
                .await
        }
        _ => Err(BanglaSttError::UnsupportedProvider),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::BanglaSttMode;

    #[test]
    fn stt_setup_is_checked_for_both_transports() {
        use crate::settings::get_default_settings;

        for mode in [BanglaSttMode::Batch, BanglaSttMode::Streaming] {
            let mut settings = get_default_settings();
            settings.bangla_stt_provider_id = DEEPGRAM_BANGLA_STT_PROVIDER_ID.into();
            settings.bangla_stt_mode = mode;
            assert_eq!(
                check_stt_setup(&settings, SpeechLanguage::Bangla),
                Err(BanglaSttError::MissingConfiguration)
            );

            settings
                .bangla_stt_api_keys
                .insert("deepgram".into(), "test-key".into());
            assert_eq!(check_stt_setup(&settings, SpeechLanguage::Bangla), Ok(()));

            settings.bangla_stt_endpoint = "not a url".into();
            assert_eq!(
                check_stt_setup(&settings, SpeechLanguage::Bangla),
                Err(BanglaSttError::InvalidConfiguration)
            );

            settings.bangla_stt_provider_id = "unknown".into();
            assert_eq!(
                check_stt_setup(&settings, SpeechLanguage::Bangla),
                Err(BanglaSttError::UnsupportedProvider)
            );
        }
    }

    #[test]
    fn creates_a_16khz_mono_pcm_wav() {
        let bytes = encode_wav(&RecordedAudio {
            samples: vec![0.0, 1.0, -1.0],
            sample_rate: 16_000,
            channels: 1,
            language: SpeechLanguage::Bangla,
        })
        .unwrap();
        assert_eq!(&bytes[..4], b"RIFF");
        assert_eq!(&bytes[8..12], b"WAVE");
        assert_eq!(bytes.len(), 44 + 6);
    }

    #[test]
    fn openai_setup_ignores_deepgram_only_settings() {
        use crate::settings::get_default_settings;

        for mode in [BanglaSttMode::Batch, BanglaSttMode::Streaming] {
            let mut settings = get_default_settings();
            settings.bangla_stt_provider_id = OPENAI_BANGLA_STT_PROVIDER_ID.into();
            settings.bangla_stt_mode = mode;
            settings.bangla_stt_endpoint = "not a url".into();
            assert_eq!(
                check_stt_setup(&settings, SpeechLanguage::Bangla),
                Err(BanglaSttError::MissingConfiguration)
            );
            settings
                .bangla_romanization_api_keys
                .insert("openai".into(), "test-key".into());
            assert_eq!(check_stt_setup(&settings, SpeechLanguage::Bangla), Ok(()));
        }
    }

    #[test]
    fn recorder_audio_is_limited_for_each_language() {
        for language in [SpeechLanguage::Bangla, SpeechLanguage::English] {
            let max = language.max_samples();
            assert!(RecordedAudio::from_recorder(vec![0.0; max], language).is_ok());
            assert_eq!(
                RecordedAudio::from_recorder(vec![0.0; max + 1], language).unwrap_err(),
                BanglaSttError::AudioTooLong
            );
        }
    }

    #[test]
    fn longer_recordings_may_take_longer() {
        let timeout = |seconds: usize| {
            RecordedAudio {
                samples: vec![0.0; seconds * 16_000],
                sample_rate: 16_000,
                channels: 1,
                language: SpeechLanguage::English,
            }
            .request_timeout()
            .as_secs()
        };
        assert_eq!(timeout(1), 15);
        assert_eq!(timeout(2 * 60), 45);
        assert_eq!(timeout(5 * 60), 90);
    }

    #[test]
    fn only_this_computer_may_be_reached_without_encryption() {
        for allowed in [
            "https://api.deepgram.com/v1/listen",
            "http://localhost:8080/v1/listen",
            "http://127.0.0.1:8080/v1/listen",
            "http://[::1]:8080/v1/listen",
        ] {
            assert!(parse_endpoint(allowed).is_ok(), "{allowed}");
        }
        for refused in [
            "http://api.deepgram.com/v1/listen",
            "http://192.168.1.5/v1/listen",
            "http://localhost.example.com/v1/listen",
            "http://127.0.0.1.example.com/v1/listen",
            "ws://api.deepgram.com/v1/listen",
            "ftp://localhost/v1/listen",
            "not a url",
        ] {
            assert_eq!(
                parse_endpoint(refused).unwrap_err(),
                BanglaSttError::InvalidConfiguration,
                "{refused}"
            );
        }
    }

    #[test]
    fn an_unencrypted_address_is_found_before_recording() {
        let mut settings = crate::settings::get_default_settings();
        settings.bangla_stt_provider_id = DEEPGRAM_BANGLA_STT_PROVIDER_ID.into();
        settings.english_stt_provider_id = DEEPGRAM_BANGLA_STT_PROVIDER_ID.into();
        settings.set_bangla_stt_api_key("deepgram".into(), "test-key".into());
        settings.bangla_stt_endpoint = "http://api.deepgram.com/v1/listen".into();
        // Bangla sends whole recordings here, and English streams.
        for language in [SpeechLanguage::Bangla, SpeechLanguage::English] {
            assert_eq!(
                check_stt_setup(&settings, language),
                Err(BanglaSttError::InvalidConfiguration)
            );
        }
    }

    #[test]
    fn english_uses_its_own_service_with_the_shared_key() {
        let mut settings = crate::settings::get_default_settings();
        settings.bangla_stt_provider_id = OPENAI_BANGLA_STT_PROVIDER_ID.into();
        settings.english_stt_provider_id = DEEPGRAM_BANGLA_STT_PROVIDER_ID.into();
        settings.set_bangla_stt_api_key("openai".into(), "test-key".into());
        assert_eq!(check_stt_setup(&settings, SpeechLanguage::Bangla), Ok(()));
        assert_eq!(
            check_stt_setup(&settings, SpeechLanguage::English),
            Err(BanglaSttError::MissingConfiguration)
        );
        settings.set_bangla_stt_api_key("deepgram".into(), "test-key".into());
        assert_eq!(check_stt_setup(&settings, SpeechLanguage::English), Ok(()));
        settings.english_stt_provider_id = OPENAI_BANGLA_STT_PROVIDER_ID.into();
        assert_eq!(check_stt_setup(&settings, SpeechLanguage::English), Ok(()));
    }

    #[test]
    fn transcripts_must_contain_text() {
        assert_eq!(
            BanglaTranscript::new("  \n\t ".to_string()).unwrap_err(),
            BanglaSttError::EmptyTranscript
        );
    }
}
