use std::time::{Duration, Instant};

use qp_core::{AiProviderKind, AiTestResult, AppError, AppResult};
use reqwest::Client;
use serde_json::{json, Value};

const REQUEST_TIMEOUT: Duration = Duration::from_secs(60);

#[derive(Clone)]
pub struct LlmClient {
    http: Client,
}

impl Default for LlmClient {
    fn default() -> Self {
        Self::new()
    }
}

impl LlmClient {
    pub fn new() -> Self {
        let http = Client::builder()
            .timeout(REQUEST_TIMEOUT)
            .build()
            .unwrap_or_else(|_| Client::new());
        Self { http }
    }

    pub async fn test_connection(
        &self,
        kind: AiProviderKind,
        endpoint: &str,
        api_key: Option<&str>,
    ) -> AppResult<AiTestResult> {
        let base = endpoint.trim_end_matches('/');
        let start = Instant::now();

        match kind {
            AiProviderKind::Ollama => {
                let resp = self
                    .http
                    .get(format!("{base}/api/tags"))
                    .send()
                    .await
                    .map_err(|e| AppError::ConnectionFailed(format!("Ollama unreachable: {e}")))?;
                if !resp.status().is_success() {
                    return Err(AppError::ConnectionFailed(format!(
                        "Ollama returned HTTP {}",
                        resp.status()
                    )));
                }
                let body: Value = resp
                    .json()
                    .await
                    .map_err(|e| AppError::Internal(format!("invalid Ollama response: {e}")))?;
                let models = body["models"]
                    .as_array()
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|m| m["name"].as_str().map(String::from))
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default();

                Ok(AiTestResult {
                    success: true,
                    latency_ms: start.elapsed().as_millis() as u64,
                    message: format!("Connected to Ollama ({} local model(s) found)", models.len()),
                    available_models: models,
                })
            }
            AiProviderKind::OpenAi => {
                let key = require_api_key(api_key, "OpenAI")?;
                let resp = self
                    .http
                    .get(format!("{base}/models"))
                    .bearer_auth(key)
                    .send()
                    .await
                    .map_err(|e| AppError::ConnectionFailed(format!("OpenAI request failed: {e}")))?;
                if !resp.status().is_success() {
                    return Err(AppError::AuthenticationFailed(format!(
                        "OpenAI returned HTTP {}",
                        resp.status()
                    )));
                }
                Ok(AiTestResult {
                    success: true,
                    latency_ms: start.elapsed().as_millis() as u64,
                    message: "Connected to OpenAI API".into(),
                    available_models: vec!["gpt-4o-mini".into(), "gpt-4o".into()],
                })
            }
            AiProviderKind::Gemini => {
                let key = require_api_key(api_key, "Google Gemini")?;
                let resp = self
                    .http
                    .get(format!("{base}/models"))
                    .header("x-goog-api-key", key)
                    .send()
                    .await
                    .map_err(|e| AppError::ConnectionFailed(format!("Gemini request failed: {e}")))?;
                if !resp.status().is_success() {
                    return Err(AppError::AuthenticationFailed(format!(
                        "Gemini returned HTTP {}",
                        resp.status()
                    )));
                }
                Ok(AiTestResult {
                    success: true,
                    latency_ms: start.elapsed().as_millis() as u64,
                    message: "Connected to Google Gemini API".into(),
                    available_models: vec!["gemini-2.5-flash".into(), "gemini-2.5-pro".into()],
                })
            }
            AiProviderKind::Anthropic => {
                let key = require_api_key(api_key, "Anthropic")?;
                let resp = self
                    .http
                    .get(format!("{base}/models"))
                    .header("x-api-key", key)
                    .header("anthropic-version", "2023-06-01")
                    .send()
                    .await
                    .map_err(|e| {
                        AppError::ConnectionFailed(format!("Anthropic request failed: {e}"))
                    })?;
                if !resp.status().is_success() {
                    return Err(AppError::AuthenticationFailed(format!(
                        "Anthropic returned HTTP {}",
                        resp.status()
                    )));
                }
                Ok(AiTestResult {
                    success: true,
                    latency_ms: start.elapsed().as_millis() as u64,
                    message: "Connected to Anthropic Claude API".into(),
                    available_models: vec!["claude-sonnet-4-20250514".into()],
                })
            }
        }
    }

    pub async fn complete(
        &self,
        kind: AiProviderKind,
        endpoint: &str,
        model: &str,
        api_key: Option<&str>,
        system_prompt: &str,
        user_prompt: &str,
        json_mode: bool,
    ) -> AppResult<String> {
        let base = endpoint.trim_end_matches('/');

        match kind {
            AiProviderKind::Ollama => {
                let mut payload = json!({
                    "model": model,
                    "stream": false,
                    "messages": [
                        { "role": "system", "content": system_prompt },
                        { "role": "user", "content": user_prompt }
                    ]
                });
                if json_mode {
                    payload["format"] = json!("json");
                }

                let resp = self
                    .http
                    .post(format!("{base}/api/chat"))
                    .json(&payload)
                    .send()
                    .await
                    .map_err(|e| AppError::ConnectionFailed(format!("Ollama chat failed: {e}")))?;
                if !resp.status().is_success() {
                    let status = resp.status();
                    let text = resp.text().await.unwrap_or_default();
                    return Err(AppError::ConnectionFailed(format!(
                        "Ollama error ({status}): {text}"
                    )));
                }
                let body: Value = resp
                    .json()
                    .await
                    .map_err(|e| AppError::Internal(format!("invalid Ollama JSON: {e}")))?;
                body["message"]["content"]
                    .as_str()
                    .map(String::from)
                    .ok_or_else(|| AppError::Internal("missing Ollama message content".into()))
            }
            AiProviderKind::OpenAi => {
                let key = require_api_key(api_key, "OpenAI")?;
                let mut payload = json!({
                    "model": model,
                    "temperature": 0.1,
                    "messages": [
                        { "role": "system", "content": system_prompt },
                        { "role": "user", "content": user_prompt }
                    ]
                });
                if json_mode {
                    payload["response_format"] = json!({ "type": "json_object" });
                }

                let resp = self
                    .http
                    .post(format!("{base}/chat/completions"))
                    .bearer_auth(key)
                    .json(&payload)
                    .send()
                    .await
                    .map_err(|e| AppError::ConnectionFailed(format!("OpenAI chat failed: {e}")))?;
                if !resp.status().is_success() {
                    let status = resp.status();
                    let text = resp.text().await.unwrap_or_default();
                    return Err(AppError::ConnectionFailed(format!(
                        "OpenAI error ({status}): {text}"
                    )));
                }
                let body: Value = resp
                    .json()
                    .await
                    .map_err(|e| AppError::Internal(format!("invalid OpenAI JSON: {e}")))?;
                body["choices"][0]["message"]["content"]
                    .as_str()
                    .map(String::from)
                    .ok_or_else(|| AppError::Internal("missing OpenAI completion content".into()))
            }
            AiProviderKind::Gemini => {
                let key = require_api_key(api_key, "Google Gemini")?;
                let mut gen_cfg = json!({ "temperature": 0.1 });
                if json_mode {
                    gen_cfg["responseMimeType"] = json!("application/json");
                }
                let payload = json!({
                    "systemInstruction": { "parts": [{ "text": system_prompt }] },
                    "contents": [{ "role": "user", "parts": [{ "text": user_prompt }] }],
                    "generationConfig": gen_cfg
                });

                let resp = self
                    .http
                    .post(format!("{base}/models/{model}:generateContent"))
                    .header("x-goog-api-key", key)
                    .json(&payload)
                    .send()
                    .await
                    .map_err(|e| AppError::ConnectionFailed(format!("Gemini chat failed: {e}")))?;
                if !resp.status().is_success() {
                    let status = resp.status();
                    let text = resp.text().await.unwrap_or_default();
                    return Err(AppError::ConnectionFailed(format!(
                        "Gemini error ({status}): {text}"
                    )));
                }
                let body: Value = resp
                    .json()
                    .await
                    .map_err(|e| AppError::Internal(format!("invalid Gemini JSON: {e}")))?;
                body["candidates"][0]["content"]["parts"][0]["text"]
                    .as_str()
                    .map(String::from)
                    .ok_or_else(|| AppError::Internal("missing Gemini response text".into()))
            }
            AiProviderKind::Anthropic => {
                let key = require_api_key(api_key, "Anthropic")?;
                let payload = json!({
                    "model": model,
                    "max_tokens": 2048,
                    "system": system_prompt,
                    "messages": [
                        { "role": "user", "content": user_prompt }
                    ]
                });

                let resp = self
                    .http
                    .post(format!("{base}/messages"))
                    .header("x-api-key", key)
                    .header("anthropic-version", "2023-06-01")
                    .json(&payload)
                    .send()
                    .await
                    .map_err(|e| {
                        AppError::ConnectionFailed(format!("Anthropic chat failed: {e}"))
                    })?;
                if !resp.status().is_success() {
                    let status = resp.status();
                    let text = resp.text().await.unwrap_or_default();
                    return Err(AppError::ConnectionFailed(format!(
                        "Anthropic error ({status}): {text}"
                    )));
                }
                let body: Value = resp
                    .json()
                    .await
                    .map_err(|e| AppError::Internal(format!("invalid Anthropic JSON: {e}")))?;
                body["content"][0]["text"]
                    .as_str()
                    .map(String::from)
                    .ok_or_else(|| AppError::Internal("missing Anthropic response text".into()))
            }
        }
    }
}

fn require_api_key<'a>(api_key: Option<&'a str>, provider: &str) -> AppResult<&'a str> {
    api_key
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| AppError::Validation(format!("{provider} requires an API key")))
}
