//! OpenAI GPT-Transcribe batch adapter.
//!
//! Contract (verified 2026-12): `POST /v1/audio/transcriptions` with
//! `Authorization: Bearer <API key>` and a multipart form holding `model`,
//! repeated `languages[]` hints, and the WAV as `file`. The transcript is the
//! JSON `text` field.
//!
//! The address is fixed. `bangla_stt_endpoint` belongs to Deepgram, so using it
//! here could send an OpenAI key to another service.

use super::{
    encode_wav, map_request_error, BanglaTranscript, BanglaTranscriptionProvider,
    CancellationContext, CloudTranscriptionError, RecordedAudio, TranscriptionFuture,
};
use crate::settings::{AppSettings, OPENAI_BANGLA_STT_PROVIDER_ID};
use reqwest::header::{HeaderValue, AUTHORIZATION, CONTENT_TYPE};
use reqwest::StatusCode;
use serde::Deserialize;
use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::time::Duration;

const TRANSCRIPTIONS_URL: &str = "https://api.openai.com/v1/audio/transcriptions";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(45);
/// Bangla speech with English words mixed in.
const LANGUAGES: [&str; 2] = ["bn", "en"];

pub(crate) struct OpenAiTranscribeProvider;

impl BanglaTranscriptionProvider for OpenAiTranscribeProvider {
    fn transcribe<'a>(
        &'a self,
        audio: RecordedAudio,
        settings: &'a AppSettings,
        cancellation: CancellationContext,
    ) -> TranscriptionFuture<'a> {
        Box::pin(async move {
            let (api_key, model) = credentials(settings)?;
            request_transcript(
                TRANSCRIPTIONS_URL,
                api_key,
                model,
                audio,
                cancellation,
                REQUEST_TIMEOUT,
            )
            .await
        })
    }
}

/// The API key and model from settings. Also used to check the setup before
/// recording, so it must not touch the network.
pub(super) fn credentials(settings: &AppSettings) -> Result<(&str, &str), CloudTranscriptionError> {
    let api_key = settings
        .bangla_stt_api_key(OPENAI_BANGLA_STT_PROVIDER_ID)
        .trim();
    let model = settings
        .bangla_stt_models
        .get(OPENAI_BANGLA_STT_PROVIDER_ID)
        .map(String::as_str)
        .unwrap_or("")
        .trim();
    if api_key.is_empty() || model.is_empty() {
        return Err(CloudTranscriptionError::MissingConfiguration);
    }
    Ok((api_key, model))
}

/// Send the recording once. There is no retry, because every accepted request
/// is billed.
async fn request_transcript(
    url: &str,
    api_key: &str,
    model: &str,
    audio: RecordedAudio,
    cancellation: CancellationContext,
    timeout: Duration,
) -> Result<BanglaTranscript, CloudTranscriptionError> {
    if cancellation.is_cancelled() {
        return Err(CloudTranscriptionError::Cancelled);
    }

    let mut auth = HeaderValue::from_str(&format!("Bearer {api_key}"))
        .map_err(|_| CloudTranscriptionError::InvalidConfiguration)?;
    auth.set_sensitive(true);
    let (content_type, body) = multipart_body(model, &encode_wav(&audio)?);

    let response = reqwest::Client::builder()
        .connect_timeout(timeout)
        .timeout(timeout)
        // A redirect could pass the recording on to another server.
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| CloudTranscriptionError::Provider)?
        .post(url)
        .header(AUTHORIZATION, auth)
        .header(CONTENT_TYPE, content_type)
        .body(body)
        .send()
        .await
        .map_err(map_request_error)?;
    if cancellation.is_cancelled() {
        return Err(CloudTranscriptionError::Cancelled);
    }
    if !response.status().is_success() {
        // The body may repeat private details, so only the status is used.
        return Err(map_status(response.status()));
    }

    let reply = response
        .json::<TranscriptionReply>()
        .await
        .map_err(|error| {
            if error.is_timeout() {
                CloudTranscriptionError::Timeout
            } else {
                CloudTranscriptionError::MalformedResponse
            }
        })?;
    if cancellation.is_cancelled() {
        return Err(CloudTranscriptionError::Cancelled);
    }
    BanglaTranscript::new(reply.text)
}

/// The `Content-Type` value and the form itself.
fn multipart_body(model: &str, wav: &[u8]) -> (String, Vec<u8>) {
    // Random, so it will not appear inside the audio.
    let random = || RandomState::new().build_hasher().finish();
    let boundary = format!("kotha{:016x}{:016x}", random(), random());
    let mut body = Vec::with_capacity(wav.len() + 1024);
    let mut add_field = |name: &str, value: &str| {
        body.extend_from_slice(
            format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n"
            )
            .as_bytes(),
        );
    };
    add_field("model", model);
    for language in LANGUAGES {
        add_field("languages[]", language);
    }
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; \
             filename=\"recording.wav\"\r\nContent-Type: audio/wav\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(wav);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    (format!("multipart/form-data; boundary={boundary}"), body)
}

fn map_status(status: StatusCode) -> CloudTranscriptionError {
    match status {
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => CloudTranscriptionError::Authentication,
        // OpenAI also answers 429 when the account has no credit left.
        StatusCode::TOO_MANY_REQUESTS => CloudTranscriptionError::RateLimited,
        // The address is fixed, so only the model can be missing.
        StatusCode::NOT_FOUND => CloudTranscriptionError::InvalidConfiguration,
        StatusCode::PAYLOAD_TOO_LARGE => CloudTranscriptionError::AudioTooLong,
        _ => CloudTranscriptionError::Provider,
    }
}

#[derive(Deserialize)]
struct TranscriptionReply {
    text: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::get_default_settings;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::{TcpListener, TcpStream};

    fn audio() -> RecordedAudio {
        RecordedAudio {
            samples: vec![0.5; 160],
            sample_rate: 16_000,
            channels: 1,
        }
    }

    async fn read_request(socket: &mut TcpStream) -> Vec<u8> {
        let mut request = Vec::new();
        let mut chunk = [0; 4096];
        loop {
            let read = socket.read(&mut chunk).await.unwrap();
            assert_ne!(read, 0, "the request ended early");
            request.extend_from_slice(&chunk[..read]);
            // The closing boundary is the only place with this ending.
            if request.ends_with(b"--\r\n") {
                return request;
            }
        }
    }

    /// Answers every request with `response` and counts them.
    async fn serve(response: String) -> (String, Arc<AtomicUsize>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/v1", listener.local_addr().unwrap());
        let requests = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&requests);
        tokio::spawn(async move {
            loop {
                let (mut socket, _) = listener.accept().await.unwrap();
                counter.fetch_add(1, Ordering::SeqCst);
                read_request(&mut socket).await;
                socket.write_all(response.as_bytes()).await.unwrap();
            }
        });
        (url, requests)
    }

    fn reply(status: &str, headers: &str, body: &str) -> String {
        format!(
            "HTTP/1.1 {status}\r\n{headers}content-length: {}\r\nconnection: close\r\n\r\n{body}",
            body.len()
        )
    }

    async fn send(
        url: &str,
        timeout: Duration,
    ) -> Result<BanglaTranscript, CloudTranscriptionError> {
        request_transcript(
            url,
            "test-key",
            "gpt-transcribe",
            audio(),
            CancellationContext::new(|| false),
            timeout,
        )
        .await
    }

    #[tokio::test]
    async fn sends_the_recording_as_a_form_and_reads_the_text() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!(
            "http://{}/v1/audio/transcriptions",
            listener.local_addr().unwrap()
        );
        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let request = read_request(&mut socket).await;
            let body = r#"{"text":" আমি ভালো আছি ","languages":[{"code":"bn"}]}"#;
            socket
                .write_all(reply("200 OK", "", body).as_bytes())
                .await
                .unwrap();
            request
        });

        let transcript = send(&url, REQUEST_TIMEOUT).await.unwrap();
        assert_eq!(transcript.text, "আমি ভালো আছি");

        let request = server.await.unwrap();
        let wav = encode_wav(&audio()).unwrap();
        assert!(request.windows(wav.len()).any(|part| part == wav));
        let text = String::from_utf8_lossy(&request);
        assert!(text.starts_with("POST /v1/audio/transcriptions HTTP/1.1"));
        assert!(text.contains("authorization: Bearer test-key"));
        assert!(text.contains("name=\"model\"\r\n\r\ngpt-transcribe\r\n"));
        assert!(text.contains("name=\"languages[]\"\r\n\r\nbn\r\n"));
        assert!(text.contains("name=\"languages[]\"\r\n\r\nen\r\n"));
        assert!(text.contains("filename=\"recording.wav\"\r\nContent-Type: audio/wav\r\n\r\nRIFF"));
    }

    #[tokio::test]
    async fn failures_are_mapped_and_sent_only_once() {
        for (status, error) in [
            ("401 Unauthorized", CloudTranscriptionError::Authentication),
            ("403 Forbidden", CloudTranscriptionError::Authentication),
            (
                "404 Not Found",
                CloudTranscriptionError::InvalidConfiguration,
            ),
            (
                "413 Payload Too Large",
                CloudTranscriptionError::AudioTooLong,
            ),
            (
                "429 Too Many Requests",
                CloudTranscriptionError::RateLimited,
            ),
            (
                "500 Internal Server Error",
                CloudTranscriptionError::Provider,
            ),
        ] {
            let (url, requests) = serve(reply(status, "", "{}")).await;
            assert_eq!(send(&url, REQUEST_TIMEOUT).await.unwrap_err(), error);
            assert_eq!(requests.load(Ordering::SeqCst), 1, "{status}");
        }
    }

    #[tokio::test]
    async fn redirects_are_not_followed() {
        let (other_url, other_requests) = serve(reply("200 OK", "", r#"{"text":"আমি"}"#)).await;
        let location = format!("location: {other_url}\r\n");
        let (url, _) = serve(reply("307 Temporary Redirect", &location, "")).await;

        assert_eq!(
            send(&url, REQUEST_TIMEOUT).await.unwrap_err(),
            CloudTranscriptionError::Provider
        );
        assert_eq!(other_requests.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn empty_and_unexpected_replies_are_rejected() {
        let (url, _) = serve(reply("200 OK", "", r#"{"text":" "}"#)).await;
        assert_eq!(
            send(&url, REQUEST_TIMEOUT).await.unwrap_err(),
            CloudTranscriptionError::EmptyTranscript
        );
        let (url, _) = serve(reply("200 OK", "", "not json")).await;
        assert_eq!(
            send(&url, REQUEST_TIMEOUT).await.unwrap_err(),
            CloudTranscriptionError::MalformedResponse
        );
    }

    #[tokio::test]
    async fn a_silent_server_times_out() {
        // Accepts the connection but never answers.
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        assert_eq!(
            send(&url, Duration::from_millis(200)).await.unwrap_err(),
            CloudTranscriptionError::Timeout
        );
    }

    #[tokio::test]
    async fn a_cancelled_recording_is_never_sent() {
        let (url, requests) = serve(reply("200 OK", "", r#"{"text":"আমি"}"#)).await;
        let result = request_transcript(
            &url,
            "test-key",
            "gpt-transcribe",
            audio(),
            CancellationContext::new(|| true),
            REQUEST_TIMEOUT,
        )
        .await;
        assert_eq!(result.unwrap_err(), CloudTranscriptionError::Cancelled);
        assert_eq!(requests.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn uses_the_shared_openai_key_and_never_the_deepgram_one() {
        let mut settings = get_default_settings();
        settings
            .bangla_stt_api_keys
            .insert("deepgram".into(), "deepgram-key".into());
        assert_eq!(
            credentials(&settings),
            Err(CloudTranscriptionError::MissingConfiguration)
        );

        settings
            .bangla_romanization_api_keys
            .insert("openai".into(), " openai-key ".into());
        assert_eq!(credentials(&settings), Ok(("openai-key", "gpt-transcribe")));
    }
}
