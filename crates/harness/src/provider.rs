//! LLM provider abstraction. The advisor code talks to a [`Provider`]
//! trait; the real implementation is the Anthropic Messages API over raw
//! HTTP (no official Rust SDK), and tests use [`MockProvider`] — no test
//! ever touches the network.

use serde_json::{json, Value};

use crate::error::HarnessError;

/// One structured completion: system + user text, constrained to `schema`.
pub struct CompletionRequest {
    pub system: String,
    pub user: String,
    /// JSON schema for structured output (`output_config.format`).
    pub schema: Value,
}

pub trait Provider {
    /// Return the model's JSON text (guaranteed schema-shaped by the API for
    /// the real provider; still re-validated by the caller).
    fn complete(&self, request: &CompletionRequest) -> Result<String, HarnessError>;

    /// Human-readable provider/model label for report stamping.
    fn label(&self) -> String;
}

// -------------------------------------------------------------- Anthropic

/// Anthropic Messages API (`POST /v1/messages`) with structured outputs.
pub struct AnthropicProvider {
    api_key: String,
    model: String,
    base_url: String,
}

impl AnthropicProvider {
    /// Reads `ANTHROPIC_API_KEY` from the environment; model defaults to
    /// `claude-opus-5` (override with `FMEA_FORGE_AI_MODEL`).
    pub fn from_env() -> Result<AnthropicProvider, HarnessError> {
        let api_key =
            std::env::var("ANTHROPIC_API_KEY").map_err(|_| HarnessError::MissingApiKey)?;
        let model =
            std::env::var("FMEA_FORGE_AI_MODEL").unwrap_or_else(|_| "claude-opus-5".to_string());
        Ok(AnthropicProvider {
            api_key,
            model,
            base_url: "https://api.anthropic.com".to_string(),
        })
    }
}

impl Provider for AnthropicProvider {
    fn complete(&self, request: &CompletionRequest) -> Result<String, HarnessError> {
        let body = json!({
            "model": self.model,
            "max_tokens": 16000,
            "system": request.system,
            "output_config": {"format": {"type": "json_schema", "schema": request.schema}},
            "messages": [{"role": "user", "content": request.user}],
        });

        let response = ureq::post(&format!("{}/v1/messages", self.base_url))
            .set("x-api-key", &self.api_key)
            .set("anthropic-version", "2023-06-01")
            .set("content-type", "application/json")
            .send_json(body)
            .map_err(|e| match e {
                ureq::Error::Status(code, resp) => {
                    let text = resp.into_string().unwrap_or_default();
                    HarnessError::Http(format!("HTTP {code}: {text}"))
                }
                other => HarnessError::Http(other.to_string()),
            })?;

        let parsed: Value = response
            .into_json()
            .map_err(|e| HarnessError::ResponseShape(format!("invalid JSON body: {e}")))?;

        // A safety-classifier decline is an HTTP 200 with stop_reason
        // "refusal" — check before reading content.
        if parsed.get("stop_reason").and_then(Value::as_str) == Some("refusal") {
            let category = parsed
                .pointer("/stop_details/category")
                .and_then(Value::as_str)
                .map(str::to_string);
            return Err(HarnessError::Refusal { category });
        }

        // First text block carries the schema-constrained JSON.
        let text = parsed
            .get("content")
            .and_then(Value::as_array)
            .and_then(|blocks| {
                blocks
                    .iter()
                    .find(|b| b.get("type").and_then(Value::as_str) == Some("text"))
                    .and_then(|b| b.get("text"))
                    .and_then(Value::as_str)
            })
            .ok_or_else(|| HarnessError::ResponseShape("no text block in content".into()))?;
        Ok(text.to_string())
    }

    fn label(&self) -> String {
        format!("anthropic/{}", self.model)
    }
}

// ------------------------------------------------------------------- Mock

/// Canned-response provider for tests. Records the requests it received so
/// tests can assert on what would have left the machine.
#[derive(Default)]
pub struct MockProvider {
    pub responses: std::cell::RefCell<Vec<String>>,
    pub seen: std::cell::RefCell<Vec<(String, String)>>,
}

impl MockProvider {
    pub fn with_responses(responses: Vec<&str>) -> MockProvider {
        MockProvider {
            responses: std::cell::RefCell::new(
                responses.into_iter().rev().map(str::to_string).collect(),
            ),
            seen: std::cell::RefCell::new(Vec::new()),
        }
    }
}

impl Provider for MockProvider {
    fn complete(&self, request: &CompletionRequest) -> Result<String, HarnessError> {
        self.seen
            .borrow_mut()
            .push((request.system.clone(), request.user.clone()));
        self.responses
            .borrow_mut()
            .pop()
            .ok_or_else(|| HarnessError::Http("mock provider exhausted".into()))
    }

    fn label(&self) -> String {
        "mock".to_string()
    }
}
