//! Deepgram Nova-3 batch adapter.
//!
//! Contract (verified 2026-08): `POST /v1/listen` with `Authorization: Token
//! <API key>`, binary `audio/wav`, `model=nova-3`, `language`, and a result
//! at `results.channels[0].alternatives[0].transcript`. Keep Deepgram-specific
//! transport details here so a provider swap does not affect actions or audio.

use super::{
    encode_wav, map_request_error, parse_endpoint, BanglaSttError, BanglaTranscript,
    BanglaTranscriptionProvider, CancellationContext, RecordedAudio, TranscriptionFuture,
    CONNECT_TIMEOUT,
};
use crate::settings::{AppSettings, DEEPGRAM_BANGLA_STT_PROVIDER_ID as DEEPGRAM_PROVIDER_ID};
use crate::speech_language::SpeechLanguage;
use reqwest::header::{HeaderMap, HeaderValue, AUTHORIZATION, CONTENT_TYPE};
use reqwest::{StatusCode, Url};
use serde::Deserialize;
use std::time::Duration;

const DEFAULT_DEEPGRAM_ENDPOINT: &str = "https://api.deepgram.com/v1/listen";

pub(crate) struct DeepgramNova3Provider;

impl BanglaTranscriptionProvider for DeepgramNova3Provider {
    fn transcribe<'a>(
        &'a self,
        audio: RecordedAudio,
        settings: &'a AppSettings,
        cancellation: CancellationContext,
    ) -> TranscriptionFuture<'a> {
        Box::pin(async move {
            if cancellation.is_cancelled() {
                return Err(BanglaSttError::Cancelled);
            }

            let (url, api_key) = request_target(settings, audio.language)?;
            let wav = encode_wav(&audio)?;
            let client = deepgram_client(api_key, audio.request_timeout())?;

            let response = client
                .post(url)
                .body(wav)
                .send()
                .await
                .map_err(map_request_error)?;
            if cancellation.is_cancelled() {
                return Err(BanglaSttError::Cancelled);
            }

            if !response.status().is_success() {
                return Err(map_status(response.status()));
            }

            let body = response
                .json::<DeepgramResponse>()
                .await
                .map_err(|_| BanglaSttError::MalformedResponse)?;
            if cancellation.is_cancelled() {
                return Err(BanglaSttError::Cancelled);
            }

            extract_transcript(body)
        })
    }
}

/// The request URL and API key from settings. Also used to check the setup
/// before recording, so it must not touch the network.
pub(super) fn request_target(
    settings: &AppSettings,
    language: SpeechLanguage,
) -> Result<(Url, &str), BanglaSttError> {
    let api_key = settings
        .bangla_stt_api_keys
        .get(DEEPGRAM_PROVIDER_ID)
        .map(String::as_str)
        .unwrap_or("")
        .trim();
    if api_key.is_empty() {
        return Err(BanglaSttError::MissingConfiguration);
    }

    let configured_endpoint = settings.bangla_stt_endpoint.trim();
    let endpoint = if configured_endpoint.is_empty() {
        DEFAULT_DEEPGRAM_ENDPOINT
    } else {
        configured_endpoint
    };
    let model = settings.stt_model(language, DEEPGRAM_PROVIDER_ID).trim();
    if model.is_empty() {
        return Err(BanglaSttError::MissingConfiguration);
    }

    Ok((deepgram_url(endpoint, model, language)?, api_key))
}

fn deepgram_url(
    endpoint: &str,
    model: &str,
    language: SpeechLanguage,
) -> Result<Url, BanglaSttError> {
    let mut url = parse_endpoint(endpoint)?;
    {
        let mut query = url.query_pairs_mut();
        query.append_pair("model", model);
        query.append_pair("language", language.code());
        query.append_pair("smart_format", "true");
        // Deepgram must not keep the recording or train on it.
        query.append_pair("mip_opt_out", "true");
    }
    Ok(url)
}

fn deepgram_client(api_key: &str, timeout: Duration) -> Result<reqwest::Client, BanglaSttError> {
    let mut headers = HeaderMap::new();
    headers.insert(CONTENT_TYPE, HeaderValue::from_static("audio/wav"));
    let auth = HeaderValue::from_str(&format!("Token {api_key}"))
        .map_err(|_| BanglaSttError::InvalidConfiguration)?;
    headers.insert(AUTHORIZATION, auth);
    reqwest::Client::builder()
        .default_headers(headers)
        .connect_timeout(CONNECT_TIMEOUT)
        .timeout(timeout)
        // A redirect could pass the recording on to another server.
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| BanglaSttError::Provider)
}

fn map_status(status: StatusCode) -> BanglaSttError {
    match status {
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => BanglaSttError::Authentication,
        StatusCode::TOO_MANY_REQUESTS => BanglaSttError::RateLimited,
        status if status.is_server_error() => BanglaSttError::Provider,
        _ => BanglaSttError::Provider,
    }
}

fn extract_transcript(response: DeepgramResponse) -> Result<BanglaTranscript, BanglaSttError> {
    let transcript = response
        .results
        .channels
        .first()
        .and_then(|channel| channel.alternatives.first())
        .map(|alternative| alternative.transcript.clone())
        .ok_or(BanglaSttError::MalformedResponse)?;
    BanglaTranscript::new(transcript)
}

#[derive(Deserialize)]
struct DeepgramResponse {
    results: DeepgramResults,
}

#[derive(Deserialize)]
struct DeepgramResults {
    channels: Vec<DeepgramChannel>,
}

#[derive(Deserialize)]
struct DeepgramChannel {
    alternatives: Vec<DeepgramAlternative>,
}

#[derive(Deserialize)]
struct DeepgramAlternative {
    transcript: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::get_default_settings;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    #[test]
    fn deepgram_url_includes_batch_parameters() {
        for (language, code) in [
            (SpeechLanguage::Bangla, "bn"),
            (SpeechLanguage::English, "en"),
        ] {
            let url =
                deepgram_url("https://api.deepgram.com/v1/listen", "nova-3", language).unwrap();
            let query: std::collections::HashMap<_, _> = url.query_pairs().into_owned().collect();
            assert_eq!(query["model"], "nova-3");
            assert_eq!(query["language"], code);
            assert_eq!(query["smart_format"], "true");
            assert_eq!(query["mip_opt_out"], "true");
        }
    }

    #[test]
    fn maps_actionable_http_statuses() {
        assert_eq!(
            map_status(StatusCode::UNAUTHORIZED),
            BanglaSttError::Authentication
        );
        assert_eq!(
            map_status(StatusCode::TOO_MANY_REQUESTS),
            BanglaSttError::RateLimited
        );
        assert_eq!(
            map_status(StatusCode::BAD_GATEWAY),
            BanglaSttError::Provider
        );
    }

    #[test]
    fn extracts_only_the_first_final_channel_alternative() {
        let response: DeepgramResponse = serde_json::from_value(serde_json::json!({
            "results": { "channels": [{ "alternatives": [{ "transcript": "আমি ভালো আছি" }] }] }
        }))
        .unwrap();
        assert_eq!(extract_transcript(response).unwrap().text, "আমি ভালো আছি");
    }

    #[test]
    fn rejects_missing_or_empty_provider_transcripts() {
        let missing: DeepgramResponse = serde_json::from_value(serde_json::json!({
            "results": { "channels": [] }
        }))
        .unwrap();
        assert_eq!(
            extract_transcript(missing).unwrap_err(),
            BanglaSttError::MalformedResponse
        );
        let empty: DeepgramResponse = serde_json::from_value(serde_json::json!({
            "results": { "channels": [{ "alternatives": [{ "transcript": " " }] }] }
        }))
        .unwrap();
        assert_eq!(
            extract_transcript(empty).unwrap_err(),
            BanglaSttError::EmptyTranscript
        );
    }

    #[tokio::test]
    async fn redirects_are_not_followed() {
        let other = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let other_address = other.local_addr().unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = vec![0; 4096];
            let _ = socket.read(&mut request).await.unwrap();
            let reply = format!(
                "HTTP/1.1 307 Temporary Redirect\r\nlocation: http://{other_address}/\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"
            );
            socket.write_all(reply.as_bytes()).await.unwrap();
        });

        let mut settings = get_default_settings();
        settings.bangla_stt_endpoint = format!("http://{address}/v1/listen");
        settings.set_bangla_stt_api_key(DEEPGRAM_PROVIDER_ID.into(), "test-key".into());
        let audio = RecordedAudio::from_recorder(vec![0.0; 160], SpeechLanguage::English).unwrap();
        let result = DeepgramNova3Provider
            .transcribe(audio, &settings, CancellationContext::new(|| false))
            .await;
        assert_eq!(result.unwrap_err(), BanglaSttError::Provider);
        let reached = tokio::time::timeout(Duration::from_millis(100), other.accept()).await;
        assert!(reached.is_err(), "the recording was sent to another server");
    }

    #[tokio::test]
    async fn adapter_posts_wav_with_token_auth_and_parses_the_batch_response() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = vec![0; 2048];
            let read = socket.read(&mut request).await.unwrap();
            let request = String::from_utf8_lossy(&request[..read]);
            assert!(request.starts_with("POST /v1/listen?"));
            assert!(request.contains("authorization: Token test-key"));
            assert!(request.contains("content-type: audio/wav"));
            assert!(request.contains("RIFF"));

            let body =
                r#"{"results":{"channels":[{"alternatives":[{"transcript":"আমি ভালো আছি"}]}]}}"#;
            socket
                .write_all(
                    format!(
                        "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{}",
                        body.len(), body
                    )
                    .as_bytes(),
                )
                .await
                .unwrap();
        });

        let mut settings = get_default_settings();
        settings.bangla_stt_endpoint = format!("http://{address}/v1/listen");
        settings
            .bangla_stt_api_keys
            .insert(DEEPGRAM_PROVIDER_ID.to_string(), "test-key".to_string());
        let transcript = DeepgramNova3Provider
            .transcribe(
                RecordedAudio {
                    samples: vec![0.0; 160],
                    sample_rate: 16_000,
                    channels: 1,
                    language: SpeechLanguage::Bangla,
                },
                &settings,
                CancellationContext::new(|| false),
            )
            .await
            .unwrap();
        assert_eq!(transcript.text, "আমি ভালো আছি");
        server.await.unwrap();
    }
}
