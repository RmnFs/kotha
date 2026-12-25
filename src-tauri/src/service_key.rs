//! Asks an online service whether it accepts the saved key, for the Check
//! button in settings. Only the key is sent, never audio or text.

use crate::bangla_transcription::parse_endpoint;
use crate::settings::{
    get_settings, AppSettings, DEEPGRAM_BANGLA_STT_PROVIDER_ID, OPENAI_BANGLA_STT_PROVIDER_ID,
};
use reqwest::header::{HeaderName, HeaderValue, AUTHORIZATION};
use reqwest::{StatusCode, Url};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::time::Duration;
use tauri::AppHandle;

const TIMEOUT: Duration = Duration::from_secs(10);
const GEMINI_PROVIDER_ID: &str = "gemini";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum KeyCheck {
    Works,
    Rejected,
    Offline,
    /// The service answered, but not in a way that settles it. A key with
    /// limited permissions can do this and still work for recordings.
    Unclear,
}

struct KeyRequest {
    url: Url,
    header: HeaderName,
    value: HeaderValue,
}

/// A small request that needs a valid key and costs nothing. `None` if the key
/// or the address could never work.
fn key_request(settings: &AppSettings, provider_id: &str) -> Option<KeyRequest> {
    let (url, header, prefix) = match provider_id {
        OPENAI_BANGLA_STT_PROVIDER_ID => (
            Url::parse("https://api.openai.com/v1/models").ok()?,
            AUTHORIZATION,
            "Bearer ",
        ),
        DEEPGRAM_BANGLA_STT_PROVIDER_ID => {
            // The key may belong to the server the user chose, so ask that one.
            let mut url = parse_endpoint(&settings.bangla_stt_endpoint).ok()?;
            url.set_path("/v1/auth/token");
            url.set_query(None);
            (url, AUTHORIZATION, "Token ")
        }
        GEMINI_PROVIDER_ID => (
            Url::parse("https://generativelanguage.googleapis.com/v1beta/models?pageSize=1")
                .ok()?,
            HeaderName::from_static("x-goog-api-key"),
            "",
        ),
        _ => return None,
    };
    let key = settings.service_key(provider_id).trim();
    if key.is_empty() {
        return None;
    }
    let mut value = HeaderValue::from_str(&format!("{prefix}{key}")).ok()?;
    value.set_sensitive(true);
    Some(KeyRequest { url, header, value })
}

fn read_answer(status: StatusCode, body: &str) -> KeyCheck {
    match status {
        status if status.is_success() => KeyCheck::Works,
        StatusCode::UNAUTHORIZED => KeyCheck::Rejected,
        // Gemini's way of saying that a key is wrong.
        StatusCode::BAD_REQUEST if body.contains("API_KEY_INVALID") => KeyCheck::Rejected,
        _ => KeyCheck::Unclear,
    }
}

async fn check(settings: &AppSettings, provider_id: &str) -> KeyCheck {
    let Some(request) = key_request(settings, provider_id) else {
        return KeyCheck::Rejected;
    };
    let client = reqwest::Client::builder()
        .connect_timeout(TIMEOUT)
        .timeout(TIMEOUT)
        // A redirect could pass the key on to another server.
        .redirect(reqwest::redirect::Policy::none())
        .build();
    let Ok(client) = client else {
        return KeyCheck::Unclear;
    };
    match client
        .get(request.url)
        .header(request.header, request.value)
        .send()
        .await
    {
        Ok(response) => {
            let status = response.status();
            // The answer can repeat part of the key, so it is never logged.
            read_answer(status, &response.text().await.unwrap_or_default())
        }
        Err(error) if error.is_connect() || error.is_timeout() => KeyCheck::Offline,
        Err(_) => KeyCheck::Unclear,
    }
}

/// Check the key that is saved for `provider_id`.
#[tauri::command]
#[specta::specta]
pub async fn check_service_key(app: AppHandle, provider_id: String) -> KeyCheck {
    check(&get_settings(&app), &provider_id).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::get_default_settings;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    fn settings() -> AppSettings {
        let mut settings = get_default_settings();
        for provider in ["openai", "deepgram"] {
            settings.set_bangla_stt_api_key(provider.into(), format!(" {provider}-key "));
        }
        settings
            .bangla_romanization_api_keys
            .insert("gemini".into(), "gemini-key".into());
        settings
    }

    #[test]
    fn each_service_gets_its_own_key_at_its_own_address() {
        let settings = settings();
        for (provider, url, header, value) in [
            (
                "openai",
                "https://api.openai.com/v1/models",
                "authorization",
                "Bearer openai-key",
            ),
            (
                "deepgram",
                "https://api.deepgram.com/v1/auth/token",
                "authorization",
                "Token deepgram-key",
            ),
            (
                "gemini",
                "https://generativelanguage.googleapis.com/v1beta/models?pageSize=1",
                "x-goog-api-key",
                "gemini-key",
            ),
        ] {
            let request = key_request(&settings, provider).unwrap();
            assert_eq!(request.url.as_str(), url);
            assert_eq!(request.header.as_str(), header);
            assert_eq!(request.value.to_str().unwrap(), value);
            assert!(request.value.is_sensitive());
        }
    }

    #[test]
    fn nothing_is_sent_without_a_usable_key_and_address() {
        let mut settings = settings();
        settings.bangla_stt_endpoint = "http://example.com/v1/listen".into();
        assert!(key_request(&settings, "deepgram").is_none());
        settings.set_bangla_stt_api_key("openai".into(), "  ".into());
        assert!(key_request(&settings, "openai").is_none());
        settings.set_bangla_stt_api_key("openai".into(), "two\nlines".into());
        assert!(key_request(&settings, "openai").is_none());
        assert!(key_request(&settings, "groq").is_none());
    }

    #[test]
    fn only_a_clear_refusal_counts_as_rejected() {
        let invalid = r#"{"error":{"details":[{"reason":"API_KEY_INVALID"}]}}"#;
        for (status, body, expected) in [
            (200, "{}", KeyCheck::Works),
            (401, "", KeyCheck::Rejected),
            (400, invalid, KeyCheck::Rejected),
            (400, "User location is not supported", KeyCheck::Unclear),
            (403, "", KeyCheck::Unclear),
            (404, "", KeyCheck::Unclear),
            (429, "", KeyCheck::Unclear),
            (302, "", KeyCheck::Unclear),
            (503, "", KeyCheck::Unclear),
        ] {
            let status = StatusCode::from_u16(status).unwrap();
            assert_eq!(read_answer(status, body), expected, "{status}");
        }
    }

    #[tokio::test]
    async fn asks_the_chosen_server_and_reads_its_answer() {
        for (status, expected) in [
            ("200 OK", KeyCheck::Works),
            ("401 Unauthorized", KeyCheck::Rejected),
        ] {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let address = listener.local_addr().unwrap();
            let server = tokio::spawn(async move {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut request = Vec::new();
                while !request.ends_with(b"\r\n\r\n") {
                    let mut chunk = [0; 1024];
                    let length = socket.read(&mut chunk).await.unwrap();
                    request.extend_from_slice(&chunk[..length]);
                }
                let reply = format!("HTTP/1.1 {status}\r\ncontent-length: 0\r\n\r\n");
                socket.write_all(reply.as_bytes()).await.unwrap();
                String::from_utf8(request).unwrap().to_lowercase()
            });

            let mut settings = settings();
            settings.bangla_stt_endpoint = format!("http://{address}/v1/listen?keywords=private");
            assert_eq!(check(&settings, "deepgram").await, expected);

            let request = server.await.unwrap();
            assert!(request.starts_with("get /v1/auth/token http/1.1\r\n"));
            assert!(request.contains("authorization: token deepgram-key\r\n"));
        }
    }

    #[tokio::test]
    async fn an_unreachable_server_is_offline() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        drop(listener);
        let mut settings = settings();
        settings.bangla_stt_endpoint = format!("http://{address}/v1/listen");
        assert_eq!(check(&settings, "deepgram").await, KeyCheck::Offline);
    }
}
