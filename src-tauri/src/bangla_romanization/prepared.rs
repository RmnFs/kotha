//! Romanization over an OpenAI connection that is opened while the user talks.
//!
//! The connection and the prompt are sent at the start of a recording, so only
//! the Bangla text is left to send when it ends. This is a shortcut, never a
//! requirement: on any failure the caller sends the normal request instead.
//!
//! Failures are short fixed codes. Do not log keys, text, or server messages.

use super::{provider_settings, romanization_prompt, supports_no_reasoning, OPENAI_PROVIDER_ID};
use crate::settings::AppSettings;
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::time::Duration;
use tauri::async_runtime::JoinHandle;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::sync::oneshot;
use tokio::time::{timeout, timeout_at, Instant};
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::header::AUTHORIZATION;
use tokio_tungstenite::tungstenite::http::HeaderValue;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::WebSocketStream;

const RESPONSES_URL: &str = "wss://api.openai.com/v1/responses";
const PREPARE_TIMEOUT: Duration = Duration::from_secs(10);
/// How long finished text may wait for a connection that is not ready yet.
const READY_GRACE: Duration = Duration::from_secs(1);
/// The longest silence allowed while an answer is being written. A connection
/// that died during the recording is noticed after this.
const SILENCE_TIMEOUT: Duration = Duration::from_secs(3);

type Failure = &'static str;

#[derive(Debug, PartialEq, Eq)]
pub(super) struct PreparedReply {
    pub content: String,
    pub prompt_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
}

/// Stops the worker, and so closes the connection, when it is dropped.
struct AbortOnDrop(JoinHandle<()>);

impl Drop for AbortOnDrop {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// A connection being prepared for one recording. Dropping it closes it, so
/// cancelling a recording needs no extra step.
pub(crate) struct PreparedRomanization {
    api_key: String,
    model: String,
    text: oneshot::Sender<String>,
    reply: oneshot::Receiver<Result<PreparedReply, Failure>>,
    _worker: AbortOnDrop,
}

impl PreparedRomanization {
    /// Returns `None` when the selected provider or model does not use this.
    pub(crate) fn start(settings: &AppSettings) -> Option<Self> {
        let (api_key, model) = supported_settings(settings)?;
        let prompt = romanization_prompt().ok()?;
        Some(Self::connect(RESPONSES_URL, api_key, model, prompt))
    }

    fn connect(url: &'static str, api_key: &str, model: &str, prompt: &'static str) -> Self {
        let (text_tx, text_rx) = oneshot::channel();
        let (reply_tx, reply_rx) = oneshot::channel();
        let (key, model_id) = (api_key.to_string(), model.to_string());
        let worker = tauri::async_runtime::spawn(async move {
            let _ = reply_tx.send(run(url, &key, &model_id, prompt, text_rx).await);
        });
        Self {
            api_key: api_key.to_string(),
            model: model.to_string(),
            text: text_tx,
            reply: reply_rx,
            _worker: AbortOnDrop(worker),
        }
    }

    /// Send the finished Bangla text and wait for the answer.
    pub(super) async fn finish(
        self,
        bangla_text: &str,
        settings: &AppSettings,
    ) -> Result<PreparedReply, Failure> {
        // Settings can change while recording.
        if supported_settings(settings) != Some((&self.api_key, &self.model)) {
            return Err("settings_changed");
        }
        // This fails if the worker already stopped. Its reply says why.
        let _ = self.text.send(bangla_text.to_string());
        let limit = Duration::from_secs(settings.bangla_romanization_timeout_seconds);
        match timeout(limit, self.reply).await {
            Ok(Ok(result)) => result,
            Ok(Err(_)) => Err("worker_stopped"),
            Err(_) => Err("timeout"),
        }
    }
}

fn supported_settings(settings: &AppSettings) -> Option<(&str, &str)> {
    if settings.bangla_romanization_provider_id != OPENAI_PROVIDER_ID {
        return None;
    }
    let (api_key, model, _) = provider_settings(settings, OPENAI_PROVIDER_ID).ok()?;
    supports_no_reasoning(model).then_some((api_key, model))
}

async fn run(
    url: &str,
    api_key: &str,
    model: &str,
    prompt: &str,
    mut text: oneshot::Receiver<String>,
) -> Result<PreparedReply, Failure> {
    let preparing = timeout(PREPARE_TIMEOUT, prepare(url, api_key, model, prompt));
    tokio::pin!(preparing);

    let (mut socket, prompt_id, bangla_text) = tokio::select! {
        ready = &mut preparing => {
            let (mut socket, prompt_id) = ready.map_err(|_| "prepare_timeout")??;
            let bangla_text = wait_for_text(&mut socket, &mut text).await?;
            (socket, prompt_id, bangla_text)
        }
        bangla_text = &mut text => {
            let bangla_text = bangla_text.map_err(|_| "cancelled")?;
            let (socket, prompt_id) = timeout(READY_GRACE, &mut preparing)
                .await
                .map_err(|_| "not_ready")?
                .map_err(|_| "prepare_timeout")??;
            (socket, prompt_id, bangla_text)
        }
    };

    let mut request = response_request(model, "user", &bangla_text);
    request["previous_response_id"] = json!(prompt_id);
    let response = ask(&mut socket, &request).await?;
    read_reply(&response)
}

/// Connect and send the prompt without asking for an answer. Returns the ID
/// that lets the next message continue from the prompt.
async fn prepare(
    url: &str,
    api_key: &str,
    model: &str,
    prompt: &str,
) -> Result<(WebSocketStream<impl AsyncRead + AsyncWrite + Unpin>, String), Failure> {
    let mut request = url.into_client_request().map_err(|_| "invalid_request")?;
    let mut authorization =
        HeaderValue::from_str(&format!("Bearer {api_key}")).map_err(|_| "invalid_key")?;
    authorization.set_sensitive(true);
    request.headers_mut().insert(AUTHORIZATION, authorization);
    let (mut socket, _) = tokio_tungstenite::connect_async(request)
        .await
        .map_err(|_| "connect_failed")?;

    let mut warm_up = response_request(model, "developer", prompt);
    warm_up["generate"] = json!(false);
    let response = ask(&mut socket, &warm_up).await?;
    let id = response["id"].as_str().ok_or("malformed_response")?;
    Ok((socket, id.to_string()))
}

fn response_request(model: &str, role: &str, text: &str) -> Value {
    json!({
        "type": "response.create",
        "model": model,
        "store": false,
        "reasoning": { "effort": "none" },
        "text": { "format": { "type": "json_object" } },
        "input": [{
            "type": "message",
            "role": role,
            "content": [{ "type": "input_text", "text": text }]
        }]
    })
}

/// Keep reading while the user talks, so pings are answered and a closed
/// connection is noticed before the text is ready.
async fn wait_for_text<S: AsyncRead + AsyncWrite + Unpin>(
    socket: &mut WebSocketStream<S>,
    text: &mut oneshot::Receiver<String>,
) -> Result<String, Failure> {
    loop {
        tokio::select! {
            text = &mut *text => return text.map_err(|_| "cancelled"),
            message = socket.next() => match message {
                Some(Ok(Message::Close(_))) | Some(Err(_)) | None => return Err("disconnected"),
                Some(Ok(_)) => {}
            }
        }
    }
}

/// Send one request and return its finished response.
async fn ask<S: AsyncRead + AsyncWrite + Unpin>(
    socket: &mut WebSocketStream<S>,
    request: &Value,
) -> Result<Value, Failure> {
    let mut deadline = Instant::now() + SILENCE_TIMEOUT;
    timeout_at(
        deadline,
        socket.send(Message::Text(request.to_string().into())),
    )
    .await
    .map_err(|_| "no_answer")?
    .map_err(|_| "disconnected")?;

    loop {
        let message = timeout_at(deadline, socket.next())
            .await
            .map_err(|_| "no_answer")?;
        let text = match message {
            Some(Ok(Message::Text(text))) => text,
            Some(Ok(Message::Close(_))) | Some(Err(_)) | None => return Err("disconnected"),
            Some(Ok(_)) => continue,
        };
        deadline = Instant::now() + SILENCE_TIMEOUT;

        let mut event: Value =
            serde_json::from_str(text.as_str()).map_err(|_| "malformed_response")?;
        match event["type"].as_str() {
            Some("response.completed") => return Ok(event["response"].take()),
            Some("error" | "response.failed" | "response.incomplete") => {
                return Err("provider_error")
            }
            _ => {}
        }
    }
}

fn read_reply(response: &Value) -> Result<PreparedReply, Failure> {
    let content: String = response["output"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| item["content"].as_array())
        .flatten()
        .filter(|part| part["type"] == "output_text")
        .filter_map(|part| part["text"].as_str())
        .collect();
    if content.is_empty() {
        return Err("malformed_response");
    }
    Ok(PreparedReply {
        content,
        prompt_tokens: response["usage"]["input_tokens"].as_u64(),
        output_tokens: response["usage"]["output_tokens"].as_u64(),
    })
}

#[cfg(test)]
mod tests {
    use super::super::{romanize_bangla, RomanizationInput, GEMINI_PROVIDER_ID};
    use super::*;
    use crate::bangla_transcription::CancellationContext;
    use crate::settings::get_default_settings;
    use tokio::net::{TcpListener, TcpStream};
    use tokio_tungstenite::tungstenite::handshake::server::{Request, Response};

    const PROMPT: &str = "Return JSON";
    const BANGLA: &str = "আমি ভালো আছি";

    fn openai_settings() -> AppSettings {
        let mut settings = get_default_settings();
        settings.bangla_romanization_provider_id = OPENAI_PROVIDER_ID.to_string();
        settings
            .bangla_romanization_api_keys
            .insert(OPENAI_PROVIDER_ID.to_string(), "test-key".to_string());
        settings
            .bangla_romanization_models
            .insert(OPENAI_PROVIDER_ID.to_string(), "gpt-6-luna".to_string());
        settings
    }

    async fn listen() -> (TcpListener, &'static str) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("ws://{}", listener.local_addr().unwrap());
        (listener, Box::leak(url.into_boxed_str()))
    }

    #[allow(clippy::result_large_err)]
    async fn accept(listener: TcpListener) -> WebSocketStream<TcpStream> {
        let (socket, _) = listener.accept().await.unwrap();
        tokio_tungstenite::accept_hdr_async(socket, |request: &Request, response: Response| {
            assert_eq!(request.headers()[AUTHORIZATION], "Bearer test-key");
            Ok(response)
        })
        .await
        .unwrap()
    }

    async fn receive(socket: &mut WebSocketStream<TcpStream>) -> Value {
        loop {
            if let Message::Text(text) = socket.next().await.unwrap().unwrap() {
                return serde_json::from_str(text.as_str()).unwrap();
            }
        }
    }

    async fn send(socket: &mut WebSocketStream<TcpStream>, event: Value) {
        let message = Message::Text(event.to_string().into());
        socket.send(message).await.unwrap();
    }

    async fn accept_prompt(listener: TcpListener) -> WebSocketStream<TcpStream> {
        let mut socket = accept(listener).await;
        let warm_up = receive(&mut socket).await;
        assert_eq!(warm_up["generate"], false);
        assert_eq!(warm_up["store"], false);
        assert_eq!(warm_up["reasoning"]["effort"], "none");
        assert_eq!(warm_up["input"][0]["role"], "developer");
        assert_eq!(warm_up["input"][0]["content"][0]["text"], PROMPT);
        send(
            &mut socket,
            json!({ "type": "response.completed", "response": { "id": "prompt-1" } }),
        )
        .await;
        socket
    }

    fn start(url: &'static str) -> PreparedRomanization {
        PreparedRomanization::connect(url, "test-key", "gpt-6-luna", PROMPT)
    }

    #[tokio::test]
    async fn sends_the_prompt_first_and_only_the_text_after() {
        let (listener, url) = listen().await;
        let server = tokio::spawn(async move {
            let mut socket = accept_prompt(listener).await;
            socket.send(Message::Ping("hi".into())).await.unwrap();
            let request = receive(&mut socket).await;
            assert_eq!(request["previous_response_id"], "prompt-1");
            assert!(request.get("generate").is_none());
            assert_eq!(request["input"].as_array().unwrap().len(), 1);
            assert_eq!(request["input"][0]["role"], "user");
            assert_eq!(request["input"][0]["content"][0]["text"], BANGLA);
            send(&mut socket, json!({ "type": "response.created" })).await;
            send(
                &mut socket,
                json!({ "type": "response.completed", "response": {
                    "id": "answer-1",
                    "output": [{ "type": "message", "content": [{
                        "type": "output_text",
                        "text": r#"{"romanized_text":"ami bhalo achi"}"#
                    }]}],
                    "usage": { "input_tokens": 900, "output_tokens": 12 }
                }}),
            )
            .await;
        });

        let attempt = romanize_bangla(
            RomanizationInput::new(BANGLA.to_string()).unwrap(),
            &openai_settings(),
            CancellationContext::new(|| false),
            Some(start(url)),
        )
        .await;

        assert_eq!(attempt.result.unwrap().romanized_text, "ami bhalo achi");
        assert!(attempt.diagnostics.used_prepared_connection);
        assert_eq!(attempt.diagnostics.provider_prompt_tokens, Some(900));
        assert_eq!(attempt.diagnostics.provider_output_tokens, Some(12));
        server.await.unwrap();
    }

    #[tokio::test]
    async fn a_connection_lost_while_talking_fails_right_away() {
        let (listener, url) = listen().await;
        let prepared = start(url);
        drop(accept_prompt(listener).await);

        let result = prepared.finish(BANGLA, &openai_settings()).await;
        assert_eq!(result, Err("disconnected"));
    }

    #[tokio::test]
    async fn a_server_error_is_reported_without_its_message() {
        let (listener, url) = listen().await;
        let prepared = start(url);
        let server = tokio::spawn(async move {
            let mut socket = accept_prompt(listener).await;
            receive(&mut socket).await;
            let error = json!({ "message": "private detail" });
            send(&mut socket, json!({ "type": "error", "error": error })).await;
        });

        let result = prepared.finish(BANGLA, &openai_settings()).await;
        assert_eq!(result, Err("provider_error"));
        server.await.unwrap();
    }

    #[tokio::test]
    async fn text_does_not_wait_long_for_a_slow_connection() {
        let (listener, url) = listen().await;
        let prepared = start(url);
        // Accept the connection but never answer the handshake.
        let _socket = listener.accept().await.unwrap();

        let started = Instant::now();
        let result = prepared.finish(BANGLA, &openai_settings()).await;
        assert_eq!(result, Err("not_ready"));
        assert!(started.elapsed() < READY_GRACE * 2);
    }

    #[tokio::test]
    async fn a_silent_connection_is_given_up() {
        let (listener, url) = listen().await;
        let prepared = start(url);
        let server = tokio::spawn(async move {
            let mut socket = accept_prompt(listener).await;
            receive(&mut socket).await;
            tokio::time::sleep(SILENCE_TIMEOUT * 2).await;
        });

        let started = Instant::now();
        let result = prepared.finish(BANGLA, &openai_settings()).await;
        assert_eq!(result, Err("no_answer"));
        assert!(started.elapsed() < SILENCE_TIMEOUT * 2);
        server.abort();
    }

    #[tokio::test]
    async fn dropping_it_closes_the_connection() {
        let (listener, url) = listen().await;
        let prepared = start(url);
        let mut socket = accept_prompt(listener).await;
        drop(prepared);

        let closed = timeout(Duration::from_secs(2), socket.next())
            .await
            .unwrap();
        assert!(!matches!(closed, Some(Ok(Message::Text(_)))));
    }

    #[tokio::test]
    async fn changed_settings_are_not_sent_over_the_old_connection() {
        let (_listener, url) = listen().await;
        let mut settings = openai_settings();
        settings
            .bangla_romanization_api_keys
            .insert(OPENAI_PROVIDER_ID.to_string(), "new-key".to_string());

        let result = start(url).finish(BANGLA, &settings).await;
        assert_eq!(result, Err("settings_changed"));
    }

    #[test]
    fn only_openai_models_without_reasoning_are_prepared() {
        let mut settings = openai_settings();
        assert_eq!(
            supported_settings(&settings),
            Some(("test-key", "gpt-6-luna"))
        );

        settings
            .bangla_romanization_models
            .insert(OPENAI_PROVIDER_ID.to_string(), "gpt-6.1-sol".to_string());
        assert_eq!(supported_settings(&settings), None);

        let mut settings = openai_settings();
        settings.bangla_romanization_provider_id = GEMINI_PROVIDER_ID.to_string();
        settings
            .bangla_romanization_api_keys
            .insert(GEMINI_PROVIDER_ID.to_string(), "test-key".to_string());
        assert_eq!(supported_settings(&settings), None);
    }
}
