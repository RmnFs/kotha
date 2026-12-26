//! Maps Bangla route outcomes to short overlay notices.
//!
//! The Bangla shortcut usually runs while the settings window is closed, so
//! every visible failure is also shown as a one-line overlay notice. This
//! module is the single table that decides the notice text, tone, duration,
//! and whether a failure is a setup problem that should raise the tray
//! warning. Notices carry only translation keys, never user content.

use crate::bangla_romanization::RomanizationError;
use crate::bangla_transcription::BanglaSttError;
use crate::overlay::OverlayNoticeKind;
use crate::settings::OPENAI_BANGLA_STT_PROVIDER_ID;
use std::time::Duration;

const SETUP_NOTICE_DURATION: Duration = Duration::from_secs(5);
const NOTICE_DURATION: Duration = Duration::from_secs(3);
const BRIEF_NOTICE_DURATION: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BanglaNotice {
    pub kind: OverlayNoticeKind,
    /// Key under `overlay.notice.*` in the English translation resource.
    pub message_key: &'static str,
    pub duration: Duration,
    /// Download progress for the message, if it shows any.
    pub percentage: Option<u8>,
    /// True when the user must change a Bangla setting to fix the failure.
    pub setup_problem: bool,
}

impl BanglaNotice {
    const fn setup(message_key: &'static str) -> Self {
        Self {
            kind: OverlayNoticeKind::Error,
            message_key,
            duration: SETUP_NOTICE_DURATION,
            percentage: None,
            setup_problem: true,
        }
    }

    const fn error(message_key: &'static str) -> Self {
        Self {
            kind: OverlayNoticeKind::Error,
            message_key,
            duration: NOTICE_DURATION,
            percentage: None,
            setup_problem: false,
        }
    }

    /// Raw Bangla was pasted because Romanization failed.
    const fn fallback(message_key: &'static str, setup_problem: bool) -> Self {
        Self {
            kind: OverlayNoticeKind::Warning,
            message_key,
            duration: if setup_problem {
                SETUP_NOTICE_DURATION
            } else {
                NOTICE_DURATION
            },
            percentage: None,
            setup_problem,
        }
    }

    const fn info(message_key: &'static str) -> Self {
        Self {
            kind: OverlayNoticeKind::Info,
            message_key,
            duration: BRIEF_NOTICE_DURATION,
            percentage: None,
            setup_problem: false,
        }
    }
}

/// The paste into the focused application failed.
pub(crate) const PASTE_FAILED_NOTICE: BanglaNotice = BanglaNotice::error("paste_failed");

/// The paste failed, but the text is on the clipboard to paste by hand.
pub(crate) const PASTE_FAILED_COPIED_NOTICE: BanglaNotice = BanglaNotice {
    duration: SETUP_NOTICE_DURATION,
    ..BanglaNotice::error("paste_failed_copied")
};

/// Speech recognition failed, so nothing was pasted. `None` for cancellation,
/// which the user triggered and needs no notice. `provider_id` is the service
/// that failed, so the message names the right one.
pub(crate) fn stt_failure_notice(error: BanglaSttError, provider_id: &str) -> Option<BanglaNotice> {
    use BanglaSttError as E;
    let named = |deepgram: &'static str, openai: &'static str| {
        if provider_id == OPENAI_BANGLA_STT_PROVIDER_ID {
            openai
        } else {
            deepgram
        }
    };
    Some(match error {
        E::Cancelled => return None,
        E::MissingConfiguration => {
            BanglaNotice::setup(named("stt_key_missing", "stt_openai_key_missing"))
        }
        E::Authentication => {
            BanglaNotice::setup(named("stt_key_rejected", "stt_openai_key_rejected"))
        }
        E::InvalidConfiguration | E::UnsupportedProvider => {
            BanglaNotice::setup(named("stt_check_settings", "stt_openai_check_settings"))
        }
        E::Offline => BanglaNotice::error("stt_offline"),
        E::Timeout => BanglaNotice::error(named("stt_timeout", "stt_openai_timeout")),
        E::RateLimited => BanglaNotice::error(named("stt_rate_limited", "stt_openai_rate_limited")),
        E::Provider | E::MalformedResponse => {
            BanglaNotice::error(named("stt_provider_error", "stt_openai_provider_error"))
        }
        E::EmptyAudio | E::EmptyTranscript => BanglaNotice::info("no_speech"),
        E::AudioTooLong => BanglaNotice::error("recording_too_long"),
        E::NotSetUp => BanglaNotice::setup("bangla_not_set_up"),
        E::LocalModelMissing => BanglaNotice::setup("local_model_missing"),
        E::LocalModelDownloading { percentage } => BanglaNotice {
            duration: NOTICE_DURATION,
            percentage: Some(percentage),
            ..BanglaNotice::info("local_model_downloading")
        },
        E::LocalModelLoad => BanglaNotice::setup("local_model_load"),
        E::LocalEngine => BanglaNotice::error("local_engine"),
    })
}

/// The same for English. Only what is missing on this device is worded for one
/// language.
pub(crate) fn english_failure_notice(
    error: BanglaSttError,
    provider_id: &str,
) -> Option<BanglaNotice> {
    let message_key = match error {
        BanglaSttError::NotSetUp => "english_not_set_up",
        BanglaSttError::LocalModelMissing => "english_model_missing",
        BanglaSttError::LocalModelDownloading { .. } => "english_model_downloading",
        _ => return stt_failure_notice(error, provider_id),
    };
    stt_failure_notice(error, provider_id).map(|notice| BanglaNotice {
        message_key,
        ..notice
    })
}

/// Romanization failed and the verified raw Bangla transcript was pasted
/// instead. `None` for cancellation.
pub(crate) fn romanization_fallback_notice(error: RomanizationError) -> Option<BanglaNotice> {
    use RomanizationError as E;
    Some(match error {
        E::Cancelled => return None,
        E::MissingConfiguration => BanglaNotice::fallback("fallback_key_missing", true),
        E::ServiceRetired => BanglaNotice::fallback("fallback_choose_service", true),
        E::Authentication => BanglaNotice::fallback("fallback_key_rejected", true),
        E::PermissionDenied => BanglaNotice::fallback("fallback_access_denied", true),
        E::ModelUnavailable => BanglaNotice::fallback("fallback_model_not_found", true),
        E::InvalidConfiguration | E::UnsupportedProvider => {
            BanglaNotice::fallback("fallback_check_settings", true)
        }
        E::Offline => BanglaNotice::fallback("fallback_offline", false),
        E::Timeout => BanglaNotice::fallback("fallback_timeout", false),
        E::RateLimited => BanglaNotice::fallback("fallback_rate_limited", false),
        E::InvalidRequest => BanglaNotice::fallback("fallback_refused", false),
        E::EmptyInput
        | E::EmptyResult
        | E::Provider
        | E::ProviderUnavailable
        | E::MalformedResponse => BanglaNotice::fallback("fallback_error", false),
    })
}

/// Romanization cannot run, so this recording will paste plain Bangla. Shown
/// on the pill as the recording starts. With an on-device model that needs the
/// service there is another way out: Flex writes English letters without a key.
pub(crate) fn romanization_setup_notice(
    error: RomanizationError,
    flex_would_help: bool,
) -> BanglaNotice {
    let message_key = match error {
        RomanizationError::ServiceRetired => "raw_choose_service",
        RomanizationError::MissingConfiguration if flex_would_help => "raw_key_missing_on_device",
        RomanizationError::MissingConfiguration => "raw_key_missing",
        _ => "raw_check_settings",
    };
    BanglaNotice {
        duration: NOTICE_DURATION,
        ..BanglaNotice::fallback(message_key, true)
    }
}

/// The microphone could not be started. `error_type` is the stable
/// `recording-error` category used by the settings window.
pub(crate) fn recording_start_notice(error_type: &str) -> BanglaNotice {
    match error_type {
        "microphone_permission_denied" => BanglaNotice {
            duration: SETUP_NOTICE_DURATION,
            ..BanglaNotice::error("mic_denied")
        },
        "no_input_device" => BanglaNotice::error("mic_unavailable"),
        _ => BanglaNotice::error("recording_failed"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL_STT_ERRORS: [BanglaSttError; 18] = [
        BanglaSttError::Cancelled,
        BanglaSttError::MissingConfiguration,
        BanglaSttError::UnsupportedProvider,
        BanglaSttError::InvalidConfiguration,
        BanglaSttError::EmptyAudio,
        BanglaSttError::AudioTooLong,
        BanglaSttError::Offline,
        BanglaSttError::Timeout,
        BanglaSttError::Authentication,
        BanglaSttError::RateLimited,
        BanglaSttError::Provider,
        BanglaSttError::MalformedResponse,
        BanglaSttError::EmptyTranscript,
        BanglaSttError::NotSetUp,
        BanglaSttError::LocalModelMissing,
        BanglaSttError::LocalModelDownloading { percentage: 43 },
        BanglaSttError::LocalModelLoad,
        BanglaSttError::LocalEngine,
    ];

    const ALL_ROMANIZATION_ERRORS: [RomanizationError; 17] = [
        RomanizationError::Cancelled,
        RomanizationError::MissingConfiguration,
        RomanizationError::ServiceRetired,
        RomanizationError::UnsupportedProvider,
        RomanizationError::InvalidConfiguration,
        RomanizationError::EmptyInput,
        RomanizationError::Offline,
        RomanizationError::Timeout,
        RomanizationError::Authentication,
        RomanizationError::PermissionDenied,
        RomanizationError::RateLimited,
        RomanizationError::InvalidRequest,
        RomanizationError::ModelUnavailable,
        RomanizationError::ProviderUnavailable,
        RomanizationError::Provider,
        RomanizationError::MalformedResponse,
        RomanizationError::EmptyResult,
    ];

    const STT_PROVIDERS: [&str; 2] = ["deepgram", "openai"];

    fn translation_has_notice_key(key: &str) -> bool {
        let resource: serde_json::Value =
            serde_json::from_str(include_str!("../../src/i18n/locales/en/translation.json"))
                .expect("English translation resource must be valid JSON");
        resource["overlay"]["notice"][key].is_string()
    }

    #[test]
    fn cancellation_never_shows_a_notice() {
        assert_eq!(
            stt_failure_notice(BanglaSttError::Cancelled, "deepgram"),
            None
        );
        assert_eq!(
            romanization_fallback_notice(RomanizationError::Cancelled),
            None
        );
    }

    #[test]
    fn stt_setup_problems_are_flagged_and_temporary_failures_are_not() {
        for error in [
            BanglaSttError::MissingConfiguration,
            BanglaSttError::Authentication,
            BanglaSttError::InvalidConfiguration,
            BanglaSttError::UnsupportedProvider,
            BanglaSttError::NotSetUp,
            BanglaSttError::LocalModelMissing,
            BanglaSttError::LocalModelLoad,
        ] {
            let notice = stt_failure_notice(error, "openai").unwrap();
            assert!(notice.setup_problem, "{error:?} should be a setup problem");
            assert_eq!(notice.duration, SETUP_NOTICE_DURATION);
        }
        for error in [
            BanglaSttError::Offline,
            BanglaSttError::Timeout,
            BanglaSttError::RateLimited,
            BanglaSttError::Provider,
            BanglaSttError::MalformedResponse,
        ] {
            let notice = stt_failure_notice(error, "openai").unwrap();
            assert!(!notice.setup_problem, "{error:?} is temporary");
            assert_eq!(notice.kind, OverlayNoticeKind::Error);
        }
    }

    #[test]
    fn stt_notices_name_the_service_that_failed() {
        let error = BanglaSttError::Authentication;
        let key = |provider| stt_failure_notice(error, provider).unwrap().message_key;
        assert_eq!(key("deepgram"), "stt_key_rejected");
        assert_eq!(key("openai"), "stt_openai_key_rejected");
    }

    #[test]
    fn a_running_download_shows_its_progress_and_is_not_a_problem() {
        let notice = stt_failure_notice(
            BanglaSttError::LocalModelDownloading { percentage: 43 },
            "on_device",
        )
        .unwrap();
        assert_eq!(notice.percentage, Some(43));
        assert_eq!(notice.kind, OverlayNoticeKind::Info);
        assert!(!notice.setup_problem);
    }

    #[test]
    fn a_missing_english_model_is_never_called_bangla() {
        for (error, message_key, percentage) in [
            (BanglaSttError::NotSetUp, "english_not_set_up", None),
            (
                BanglaSttError::LocalModelMissing,
                "english_model_missing",
                None,
            ),
            (
                BanglaSttError::LocalModelDownloading { percentage: 43 },
                "english_model_downloading",
                Some(43),
            ),
        ] {
            let notice = english_failure_notice(error, "on_device").unwrap();
            assert_eq!(notice.message_key, message_key);
            assert_eq!(notice.percentage, percentage);
            assert!(translation_has_notice_key(message_key));
        }
        // The services have the same names in both languages.
        let error = BanglaSttError::Authentication;
        assert_eq!(
            english_failure_notice(error, "openai"),
            stt_failure_notice(error, "openai")
        );
    }

    #[test]
    fn a_missing_key_points_to_flex_when_that_helps() {
        let key =
            |error, flex_would_help| romanization_setup_notice(error, flex_would_help).message_key;
        let missing = RomanizationError::MissingConfiguration;
        assert_eq!(key(missing, false), "raw_key_missing");
        assert_eq!(key(missing, true), "raw_key_missing_on_device");
        for flex_would_help in [false, true] {
            let retired = RomanizationError::ServiceRetired;
            assert_eq!(key(retired, flex_would_help), "raw_choose_service");
        }
    }

    #[test]
    fn no_speech_is_a_brief_informational_notice() {
        for error in [BanglaSttError::EmptyAudio, BanglaSttError::EmptyTranscript] {
            let notice = stt_failure_notice(error, "openai").unwrap();
            assert_eq!(notice.kind, OverlayNoticeKind::Info);
            assert_eq!(notice.message_key, "no_speech");
            assert_eq!(notice.duration, BRIEF_NOTICE_DURATION);
        }
    }

    #[test]
    fn romanization_fallbacks_are_warnings_and_flag_only_setup_problems() {
        for error in ALL_ROMANIZATION_ERRORS {
            let Some(notice) = romanization_fallback_notice(error) else {
                continue;
            };
            assert_eq!(notice.kind, OverlayNoticeKind::Warning);
            assert!(notice.message_key.starts_with("fallback_"));
        }
        for error in [
            RomanizationError::MissingConfiguration,
            RomanizationError::ServiceRetired,
            RomanizationError::Authentication,
            RomanizationError::PermissionDenied,
            RomanizationError::ModelUnavailable,
            RomanizationError::InvalidConfiguration,
            RomanizationError::UnsupportedProvider,
        ] {
            assert!(romanization_fallback_notice(error).unwrap().setup_problem);
        }
        for error in [
            RomanizationError::Offline,
            RomanizationError::Timeout,
            RomanizationError::RateLimited,
            RomanizationError::InvalidRequest,
            RomanizationError::Provider,
        ] {
            assert!(!romanization_fallback_notice(error).unwrap().setup_problem);
        }
    }

    #[test]
    fn every_notice_key_has_an_english_message() {
        let mut keys: Vec<&str> = ALL_STT_ERRORS
            .into_iter()
            .flat_map(|error| STT_PROVIDERS.map(|provider| stt_failure_notice(error, provider)))
            .flatten()
            .chain(
                ALL_ROMANIZATION_ERRORS
                    .into_iter()
                    .filter_map(romanization_fallback_notice),
            )
            .map(|notice| notice.message_key)
            .collect();
        keys.push(PASTE_FAILED_NOTICE.message_key);
        keys.push(PASTE_FAILED_COPIED_NOTICE.message_key);
        for error_type in ["microphone_permission_denied", "no_input_device", "other"] {
            keys.push(recording_start_notice(error_type).message_key);
        }
        for error in ALL_ROMANIZATION_ERRORS {
            for on_device in [false, true] {
                let notice = romanization_setup_notice(error, on_device);
                assert!(notice.setup_problem);
                keys.push(notice.message_key);
            }
        }
        keys.push("generic_error");

        for key in keys {
            assert!(
                translation_has_notice_key(key),
                "missing overlay.notice.{key} in en/translation.json"
            );
        }
    }

    #[test]
    fn microphone_failures_are_not_bangla_setup_problems() {
        for error_type in ["microphone_permission_denied", "no_input_device", "other"] {
            assert!(!recording_start_notice(error_type).setup_problem);
        }
    }
}
