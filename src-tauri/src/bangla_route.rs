//! Decides how the Bangla shortcut turns speech into text: on this device or
//! online, and whether an online service still has to write English letters.
//!
//! A recording keeps the route it started with, so changing a setting while
//! talking can never send that recording somewhere else.

use crate::bangla_local::{self, BanglaLocalModel, BanglaScript, LocalModelState};
use crate::bangla_romanization::{check_romanization_setup, RomanizationError};
use crate::bangla_transcription::{
    check_stt_setup, transcribe_online, BanglaSttError, BanglaTranscript, CancellationContext,
    RecordedAudio,
};
use crate::settings::{AppSettings, BanglaEngine};
use crate::speech_language::SpeechLanguage;
use tauri::AppHandle;

/// Stands in for a service name in diagnostics and error events.
pub(crate) const ON_DEVICE_PROVIDER_ID: &str = "on_device";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BanglaRoute {
    Online,
    OnDevice(BanglaLocalModel),
}

impl BanglaRoute {
    pub(crate) fn chosen(settings: &AppSettings) -> Result<Self, BanglaSttError> {
        match settings.bangla_engine {
            BanglaEngine::NotSet => Err(BanglaSttError::NotSetUp),
            BanglaEngine::Online => Ok(Self::Online),
            BanglaEngine::OnDevice => Ok(Self::OnDevice(settings.bangla_local_model)),
        }
    }

    pub(crate) fn provider_id(self, settings: &AppSettings) -> String {
        match self {
            Self::Online => settings.bangla_stt_provider_id.clone(),
            Self::OnDevice(_) => ON_DEVICE_PROVIDER_ID.to_string(),
        }
    }

    pub(crate) fn model_id(self, settings: &AppSettings) -> String {
        match self {
            Self::Online => settings
                .bangla_stt_models
                .get(&settings.bangla_stt_provider_id)
                .cloned()
                .unwrap_or_default(),
            Self::OnDevice(model) => model.id().to_string(),
        }
    }

    /// How a finished recording is transcribed, for diagnostics.
    pub(crate) fn transport(self) -> &'static str {
        match self {
            Self::Online => "batch",
            Self::OnDevice(_) => ON_DEVICE_PROVIDER_ID,
        }
    }

    /// Whether audio is sent while the user is still talking.
    pub(crate) fn streams(self, settings: &AppSettings) -> bool {
        self == Self::Online && settings.streams_audio(SpeechLanguage::Bangla)
    }

    /// The script this route's transcript is in, before any online step.
    pub(crate) fn transcript_script(self, settings: &AppSettings) -> BanglaScript {
        match self {
            Self::OnDevice(model)
                if settings.bangla_romanization_enabled
                    && model.writes_english_letters()
                    && !settings.bangla_letters_online =>
            {
                BanglaScript::EnglishLetters
            }
            _ => BanglaScript::Bangla,
        }
    }

    /// Whether the transcript still goes to a service that writes it in
    /// English letters.
    pub(crate) fn romanizes_online(self, settings: &AppSettings) -> bool {
        settings.bangla_romanization_enabled
            && self.transcript_script(settings) == BanglaScript::Bangla
    }

    /// Whether the English letters step can run, if this route has one. A
    /// recording is still useful without it, as Bangla script.
    pub(crate) fn check_romanization(
        self,
        settings: &AppSettings,
    ) -> Result<(), RomanizationError> {
        if self.romanizes_online(settings) {
            check_romanization_setup(settings)
        } else {
            Ok(())
        }
    }
}

/// The chosen route, if a recording made now could be transcribed. Reads only
/// settings and files, so a wrong key is still found after recording.
pub(crate) fn ready_route(
    app: &AppHandle,
    settings: &AppSettings,
) -> Result<BanglaRoute, BanglaSttError> {
    let route = BanglaRoute::chosen(settings)?;
    match route {
        BanglaRoute::Online => check_stt_setup(settings, SpeechLanguage::Bangla)?,
        BanglaRoute::OnDevice(_) => match bangla_local::model_state(app, settings) {
            LocalModelState::Ready => {}
            LocalModelState::Downloading { percentage } => {
                return Err(BanglaSttError::LocalModelDownloading { percentage })
            }
            LocalModelState::Missing => return Err(BanglaSttError::LocalModelMissing),
        },
    }
    Ok(route)
}

/// Transcribe a finished recording the way `route` says. A failure is returned
/// and never retried on another route, because that could send audio online
/// that the user meant to keep on this device.
pub(crate) async fn transcribe(
    app: &AppHandle,
    route: BanglaRoute,
    audio: RecordedAudio,
    settings: &AppSettings,
    cancellation: CancellationContext,
) -> Result<BanglaTranscript, BanglaSttError> {
    match route {
        BanglaRoute::Online => transcribe_online(audio, settings, cancellation).await,
        BanglaRoute::OnDevice(model) => {
            let script = route.transcript_script(settings);
            bangla_local::transcribe(app, model, script, audio.samples).await
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{get_default_settings, BanglaSttMode, DEEPGRAM_BANGLA_STT_PROVIDER_ID};
    use BanglaLocalModel::{FlexFull, FlexSmall, Sravaani};

    fn settings(english_letters: bool) -> AppSettings {
        let mut settings = get_default_settings();
        settings.bangla_romanization_enabled = english_letters;
        settings
    }

    #[test]
    fn the_engine_setting_alone_decides_where_audio_goes() {
        let mut settings = get_default_settings();
        // Keys for every service must not turn anything online by themselves.
        for provider in ["openai", "deepgram"] {
            settings.set_bangla_stt_api_key(provider.into(), "key".into());
        }
        assert_eq!(
            BanglaRoute::chosen(&settings),
            Err(BanglaSttError::NotSetUp)
        );
        settings.bangla_engine = BanglaEngine::OnDevice;
        settings.bangla_local_model = Sravaani;
        assert_eq!(
            BanglaRoute::chosen(&settings),
            Ok(BanglaRoute::OnDevice(Sravaani))
        );
        settings.bangla_engine = BanglaEngine::Online;
        assert_eq!(BanglaRoute::chosen(&settings), Ok(BanglaRoute::Online));
    }

    #[test]
    fn flex_needs_no_online_step_in_either_script() {
        for model in [FlexSmall, FlexFull] {
            let route = BanglaRoute::OnDevice(model);
            assert!(!route.romanizes_online(&settings(true)));
            assert!(!route.romanizes_online(&settings(false)));
            assert_eq!(
                route.transcript_script(&settings(true)),
                BanglaScript::EnglishLetters
            );
            assert_eq!(
                route.transcript_script(&settings(false)),
                BanglaScript::Bangla
            );
            // No key is set, and none is needed.
            assert_eq!(route.check_romanization(&settings(true)), Ok(()));
        }
    }

    #[test]
    fn flex_leaves_english_letters_to_a_service_only_when_asked() {
        for model in [FlexSmall, FlexFull] {
            let route = BanglaRoute::OnDevice(model);
            let mut letters = settings(true);
            letters.bangla_letters_online = true;
            assert!(route.romanizes_online(&letters));
            assert_eq!(route.transcript_script(&letters), BanglaScript::Bangla);
            assert_eq!(
                route.check_romanization(&letters),
                Err(RomanizationError::MissingConfiguration)
            );
            // The voice still stays on this device.
            assert!(!route.streams(&letters));

            // Bangla script needs no service, whatever was chosen for letters.
            let mut script = settings(false);
            script.bangla_letters_online = true;
            assert!(!route.romanizes_online(&script));
        }
    }

    #[test]
    fn sravaani_and_online_use_a_service_only_for_english_letters() {
        for route in [BanglaRoute::OnDevice(Sravaani), BanglaRoute::Online] {
            assert!(route.romanizes_online(&settings(true)));
            assert!(!route.romanizes_online(&settings(false)));
            assert_eq!(
                route.transcript_script(&settings(true)),
                BanglaScript::Bangla
            );
            assert_eq!(
                route.check_romanization(&settings(true)),
                Err(RomanizationError::MissingConfiguration)
            );
            assert_eq!(route.check_romanization(&settings(false)), Ok(()));
        }
    }

    #[test]
    fn audio_is_never_streamed_on_device() {
        let mut settings = get_default_settings();
        settings.bangla_stt_provider_id = DEEPGRAM_BANGLA_STT_PROVIDER_ID.into();
        settings.bangla_stt_mode = BanglaSttMode::Streaming;
        assert!(BanglaRoute::Online.streams(&settings));
        assert!(!BanglaRoute::OnDevice(FlexSmall).streams(&settings));
    }

    #[test]
    fn diagnostics_name_the_model_and_not_a_service() {
        let settings = get_default_settings();
        let route = BanglaRoute::OnDevice(FlexFull);
        assert_eq!(route.provider_id(&settings), "on_device");
        assert_eq!(route.model_id(&settings), "bangla-flex-full");
        assert_eq!(BanglaRoute::Online.provider_id(&settings), "openai");
        assert_eq!(BanglaRoute::Online.model_id(&settings), "gpt-transcribe");
    }
}
