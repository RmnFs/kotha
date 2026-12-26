//! English through an online service, when the user chose that in settings.
//!
//! Deepgram hears the audio while the user talks. OpenAI gets the finished
//! recording. An online recording never falls back to the local model, and a
//! local one never goes online.

use crate::bangla_transcription::{
    transcribe_online, BanglaStreamingManager, BanglaSttError, CancellationContext, RecordedAudio,
};
use crate::managers::audio::AudioRecordingManager;
use crate::managers::transcription::{clean_up_online_english, TranscriptionManager};
use crate::settings::{get_settings, write_settings, AppSettings, EnglishEngine};
use crate::speech_language::SpeechLanguage;
use log::{debug, warn};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager};

/// The text of a recording that has just stopped. If the live connection
/// failed, the whole recording is sent once instead.
pub(crate) async fn finish_recording(
    live: &BanglaStreamingManager,
    samples: Vec<f32>,
    settings: &AppSettings,
    cancellation: CancellationContext,
) -> Result<String, BanglaSttError> {
    match live.finish().await {
        Some(Ok(transcript)) => return Ok(clean_up_online_english(transcript.text, settings)),
        Some(Err(failure)) if !failure.fallback_allowed => return Err(failure.error),
        Some(Err(failure)) => debug!(
            "Live English transcription failed with {}; sending the whole recording",
            failure.error
        ),
        // Nothing was sent while the user talked.
        None => {}
    }
    transcribe_recording(samples, settings, cancellation).await
}

/// The text of a finished recording, sent in one request.
pub(crate) async fn transcribe_recording(
    samples: Vec<f32>,
    settings: &AppSettings,
    cancellation: CancellationContext,
) -> Result<String, BanglaSttError> {
    let audio = RecordedAudio::from_recorder(samples, SpeechLanguage::English)?;
    let transcript = transcribe_online(audio, settings, cancellation).await?;
    Ok(clean_up_online_english(transcript.text, settings))
}

/// Choose where English runs. A recording in progress is not affected.
pub(crate) fn use_engine(app: &AppHandle, engine: EnglishEngine) {
    let mut settings = get_settings(app);
    settings.english_engine = engine;
    write_settings(app, settings);
    if engine == EnglishEngine::Online {
        crate::english_local::forget_stopped_download(app);
    }

    let recorder = app.state::<Arc<AudioRecordingManager>>();
    if engine == EnglishEngine::Online && !recorder.is_recording() {
        // The local model is no longer needed, so free its memory. This can
        // wait for a running transcription, so keep it off this thread.
        let model = Arc::clone(&app.state::<Arc<TranscriptionManager>>());
        std::thread::spawn(move || {
            if model.is_model_loaded() {
                if let Err(error) = model.unload_model() {
                    warn!("Could not unload the English model: {error}");
                }
            }
        });
    }

    let _ = app.emit(
        "settings-changed",
        serde_json::json!({ "setting": "english_engine" }),
    );
    // The menu ticks the local model only while English uses it.
    crate::tray::update_tray_menu(app);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{get_default_settings, DEEPGRAM_BANGLA_STT_PROVIDER_ID};
    use futures_util::{SinkExt, StreamExt};
    use std::sync::Mutex;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::{TcpListener, TcpStream};
    use tokio_tungstenite::tungstenite::Message;

    /// How the fake Deepgram treats a live connection.
    #[derive(Clone, Copy, PartialEq)]
    enum Live {
        Works,
        HearsNothing,
        Drops,
        RejectsKey,
    }

    /// Hears "clawed" live and "from the file" in a whole recording. Returns
    /// its address and the first line of every request.
    async fn fake_deepgram(live: Live) -> (String, Arc<Mutex<Vec<String>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}/v1/listen", listener.local_addr().unwrap());
        let requests = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&requests);
        tokio::spawn(async move {
            loop {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut start = [0; 1024];
                let length = socket.peek(&mut start).await.unwrap();
                let start = String::from_utf8_lossy(&start[..length]).into_owned();
                let line = start.lines().next().unwrap().to_string();
                seen.lock().unwrap().push(line.clone());
                if line.starts_with("POST") {
                    let body = r#"{"results":{"channels":[{"alternatives":[{"transcript":"from the file"}]}]}}"#;
                    answer(&mut socket, "200 OK", body).await;
                } else if live == Live::RejectsKey {
                    answer(&mut socket, "401 Unauthorized", "").await;
                } else {
                    talk_live(socket, live).await;
                }
            }
        });
        (address, requests)
    }

    async fn answer(socket: &mut TcpStream, status: &str, body: &str) {
        let mut request = vec![0; 4096];
        let _ = socket.read(&mut request).await.unwrap();
        let length = body.len();
        let reply = format!(
            "HTTP/1.1 {status}\r\ncontent-length: {length}\r\nconnection: close\r\n\r\n{body}"
        );
        socket.write_all(reply.as_bytes()).await.unwrap();
    }

    async fn talk_live(socket: TcpStream, live: Live) {
        let mut socket = tokio_tungstenite::accept_async(socket).await.unwrap();
        while let Some(Ok(message)) = socket.next().await {
            if live == Live::Drops {
                return;
            }
            if matches!(&message, Message::Text(text) if text.contains("CloseStream")) {
                let heard = if live == Live::Works {
                    "I asked clawed"
                } else {
                    ""
                };
                let results = format!(
                    r#"{{"type":"Results","start":0.0,"duration":1.0,"is_final":true,"channel":{{"alternatives":[{{"transcript":"{heard}"}}]}}}}"#
                );
                for reply in [results, r#"{"type":"Metadata"}"#.into()] {
                    socket.send(Message::Text(reply.into())).await.unwrap();
                }
            }
        }
    }

    /// Records a moment of English with Deepgram and returns the result and
    /// what the service was asked.
    async fn record(live: Live) -> (Result<String, BanglaSttError>, Vec<String>) {
        let (address, requests) = fake_deepgram(live).await;
        let mut settings = get_default_settings();
        settings.english_stt_provider_id = DEEPGRAM_BANGLA_STT_PROVIDER_ID.into();
        settings.bangla_stt_endpoint = address;
        settings.set_bangla_stt_api_key("deepgram".into(), "test-key".into());
        settings.custom_words = vec!["Claude".into()];
        settings.word_correction_threshold = 0.5;
        // Bangla's own choices must not matter.
        settings.bangla_stt_models = [("deepgram".to_string(), "bangla-only".to_string())].into();

        let samples = vec![0.1; 480];
        let manager = BanglaStreamingManager::new();
        manager.start(&settings, SpeechLanguage::English);
        manager.feed(&samples);
        let never_cancelled = CancellationContext::new(|| false);
        let result = finish_recording(&manager, samples, &settings, never_cancelled).await;
        let requests = requests.lock().unwrap().clone();
        (result, requests)
    }

    #[tokio::test]
    async fn deepgram_hears_english_live_and_custom_words_still_work() {
        let (result, requests) = record(Live::Works).await;
        assert_eq!(result.unwrap(), "I asked Claude");
        assert_eq!(requests.len(), 1);
        assert!(requests[0].starts_with("GET"));
        assert!(requests[0].contains("model=nova-3&language=en&"));
        assert!(requests[0].contains("mip_opt_out=true"));
    }

    #[tokio::test]
    async fn a_recording_without_words_is_sent_only_once() {
        let (result, requests) = record(Live::HearsNothing).await;
        assert_eq!(result.unwrap_err(), BanglaSttError::EmptyTranscript);
        assert_eq!(requests.len(), 1);
    }

    #[tokio::test]
    async fn a_lost_live_connection_sends_the_recording_once() {
        let (result, requests) = record(Live::Drops).await;
        assert_eq!(result.unwrap(), "from the file");
        assert_eq!(requests.len(), 2);
        assert!(requests[1].starts_with("POST"));
        assert!(requests[1].contains("model=nova-3&language=en&"));
        assert!(requests[1].contains("mip_opt_out=true"));
    }

    #[tokio::test]
    async fn a_rejected_key_is_not_tried_again() {
        let (result, requests) = record(Live::RejectsKey).await;
        assert_eq!(result.unwrap_err(), BanglaSttError::Authentication);
        assert_eq!(requests.len(), 1);
    }
}
