//! Speech-to-text for the assistant composer. Each provider uses its own API.

use base64::Engine;
use serde_json::{json, Value};

use crate::client::{trim_slash, ClientConfig, ClientError};
use crate::cursor::uses_cloud_api;
use crate::provider::Provider;

/// Turns a WAV recording into text with the configured provider.
///
/// `language` is a studio code: `en`, `fr`, `nl`, or `de`.
pub fn transcribe(
    config: &ClientConfig,
    wav: &[u8],
    language: &str,
) -> Result<String, ClientError> {
    if wav.len() < 44 {
        return Err(ClientError::Message("speech empty".into()));
    }
    if config.provider.needs_key() && config.api_key.trim().is_empty() {
        return Err(ClientError::Message("API key is missing".into()));
    }
    let text = match config.provider {
        Provider::Off => {
            return Err(ClientError::Message("assistant is off".into()));
        }
        Provider::Anthropic => {
            return Err(ClientError::Message("speech unsupported".into()));
        }
        Provider::Cursor if uses_cloud_api(&config.base_url) => {
            return Err(ClientError::Message("speech unsupported".into()));
        }
        Provider::Gemini => gemini_transcribe(config, wav)?,
        Provider::OpenAi => openai_transcribe(config, wav, language, "gpt-transcribe")?,
        Provider::Mistral => openai_transcribe(config, wav, language, "voxtral-mini-transcribe-3")?,
        Provider::Ollama => {
            let model = speech_model(config, "gemma4:e2b");
            openai_transcribe(config, wav, language, &model)?
        }
        Provider::OpenAiCompat | Provider::Cursor => {
            let model = speech_model(config, "whisper-1");
            openai_transcribe(config, wav, language, &model)?
        }
    };
    let text = text.trim().to_string();
    if text.is_empty() {
        Err(ClientError::Message("speech empty".into()))
    } else {
        Ok(text)
    }
}

fn speech_model(config: &ClientConfig, fallback: &str) -> String {
    let model = config.model.trim();
    if model.is_empty() {
        fallback.to_string()
    } else {
        model.to_string()
    }
}

fn openai_transcribe(
    config: &ClientConfig,
    wav: &[u8],
    language: &str,
    model: &str,
) -> Result<String, ClientError> {
    let base = trim_slash(if config.base_url.trim().is_empty() {
        config.provider.default_base_url()
    } else {
        &config.base_url
    });
    if base.is_empty() {
        return Err(ClientError::Message("base URL is empty".into()));
    }
    let file = reqwest::blocking::multipart::Part::bytes(wav.to_vec())
        .file_name("speech.wav")
        .mime_str("audio/wav")
        .map_err(|err| ClientError::Message(err.to_string()))?;
    let mut form = reqwest::blocking::multipart::Form::new()
        .text("model", model.to_string())
        .part("file", file);
    if !language.trim().is_empty() {
        form = form.text("language", language.trim().to_string());
    }
    let mut request = speech_http()?
        .post(format!("{base}/audio/transcriptions"))
        .multipart(form);
    if !config.api_key.is_empty() {
        request = request.bearer_auth(&config.api_key);
    }
    parse_transcript(&send_text(request)?)
}

fn gemini_transcribe(config: &ClientConfig, wav: &[u8]) -> Result<String, ClientError> {
    let base = trim_slash(if config.base_url.trim().is_empty() {
        Provider::Gemini.default_base_url()
    } else {
        &config.base_url
    });
    let model = if config.model.trim().is_empty() {
        Provider::Gemini.default_model()
    } else {
        config.model.trim()
    };
    let url = format!(
        "{base}/models/{model}:generateContent?key={}",
        config.api_key
    );
    let data = base64::engine::general_purpose::STANDARD.encode(wav);
    let body = json!({
        "contents": [{
            "role": "user",
            "parts": [
                { "text": "Transcribe this recording in its original language. Reply with only the transcript." },
                { "inlineData": { "mimeType": "audio/wav", "data": data } }
            ]
        }]
    });
    let value = send_json(speech_http()?.post(url).json(&body))?;
    parse_gemini_text(&value)
}

fn speech_http() -> Result<reqwest::blocking::Client, ClientError> {
    reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(90))
        .build()
        .map_err(|err| ClientError::Message(err.to_string()))
}

fn send_text(request: reqwest::blocking::RequestBuilder) -> Result<String, ClientError> {
    let response = request
        .send()
        .map_err(|err| ClientError::Message(err.to_string()))?;
    let status = response.status();
    let text = response
        .text()
        .map_err(|err| ClientError::Message(err.to_string()))?;
    if !status.is_success() {
        return Err(ClientError::Message(format!("{status}: {text}")));
    }
    Ok(text)
}

fn send_json(request: reqwest::blocking::RequestBuilder) -> Result<Value, ClientError> {
    let text = send_text(request)?;
    serde_json::from_str(&text).map_err(|err| ClientError::Message(err.to_string()))
}

fn parse_transcript(body: &str) -> Result<String, ClientError> {
    let trimmed = body.trim();
    if trimmed.starts_with('{') {
        let value: Value =
            serde_json::from_str(trimmed).map_err(|err| ClientError::Message(err.to_string()))?;
        if let Some(text) = value.get("text").and_then(Value::as_str) {
            return Ok(text.to_string());
        }
        return Err(ClientError::Message("missing transcription text".into()));
    }
    Ok(trimmed.to_string())
}

fn parse_gemini_text(value: &Value) -> Result<String, ClientError> {
    let parts = value
        .pointer("/candidates/0/content/parts")
        .and_then(Value::as_array)
        .ok_or_else(|| ClientError::Message("missing candidates[0].content.parts".into()))?;
    let mut text = String::new();
    for part in parts {
        if let Some(piece) = part.get("text").and_then(Value::as_str) {
            text.push_str(piece);
        }
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::{parse_gemini_text, parse_transcript, speech_model, transcribe};
    use crate::client::ClientConfig;
    use crate::provider::Provider;
    use serde_json::json;

    fn config(provider: Provider) -> ClientConfig {
        ClientConfig {
            provider,
            model: String::new(),
            base_url: provider.default_base_url().into(),
            api_key: "test".into(),
        }
    }

    #[test]
    fn empty_wav_is_rejected() {
        let err = transcribe(&config(Provider::OpenAi), b"RIFF", "fr").unwrap_err();
        assert_eq!(err.to_string(), "speech empty");
    }

    #[test]
    fn anthropic_and_cursor_have_no_speech_api() {
        let wav = vec![0_u8; 64];
        let anthropic = transcribe(&config(Provider::Anthropic), &wav, "fr").unwrap_err();
        assert_eq!(anthropic.to_string(), "speech unsupported");
        let mut cursor = config(Provider::Cursor);
        cursor.base_url = "https://api.cursor.com".into();
        let cursor = transcribe(&cursor, &wav, "fr").unwrap_err();
        assert_eq!(cursor.to_string(), "speech unsupported");
    }

    #[test]
    fn openai_compat_cursor_url_is_not_the_cloud_api() {
        let mut cursor = config(Provider::Cursor);
        cursor.base_url = "http://127.0.0.1:8787/v1".into();
        cursor.api_key.clear();
        let wav = vec![0_u8; 64];
        let err = transcribe(&cursor, &wav, "en").unwrap_err();
        assert_ne!(err.to_string(), "speech unsupported");
    }

    #[test]
    fn speech_model_falls_back_when_empty() {
        let mut ollama = config(Provider::Ollama);
        assert_eq!(speech_model(&ollama, "gemma4:e2b"), "gemma4:e2b");
        ollama.model = "whisper".into();
        assert_eq!(speech_model(&ollama, "gemma4:e2b"), "whisper");
    }

    #[test]
    fn json_and_plain_transcripts_are_read() {
        assert_eq!(
            parse_transcript("{\"text\":\"Ouvre le carton.\"}").unwrap(),
            "Ouvre le carton."
        );
        assert_eq!(parse_transcript("Hello.").unwrap(), "Hello.");
        assert_eq!(
            parse_gemini_text(&json!({
                "candidates": [{ "content": { "parts": [{ "text": "Play." }] } }]
            }))
            .unwrap(),
            "Play."
        );
    }
}
