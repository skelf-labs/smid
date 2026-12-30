//! OpenAI-compatible API types.

use serde::{Deserialize, Serialize};

/// `GET /v1/models` response.
#[derive(Debug, Serialize)]
pub struct ModelsResponse {
    /// OpenAI object type (`"list"`).
    pub object: String,
    /// Models available from this server.
    pub data: Vec<ModelInfo>,
}

/// Single model entry.
#[derive(Debug, Serialize)]
pub struct ModelInfo {
    /// Client-visible model identifier.
    pub id: String,
    /// OpenAI object type (`"model"`).
    pub object: String,
    /// Unix timestamp in seconds when the server started.
    pub created: u64,
    /// Organization that owns the model (`"smid"`).
    pub owned_by: String,
}

/// `POST /v1/chat/completions` request.
#[derive(Debug, Default, Deserialize)]
pub struct ChatCompletionRequest {
    /// Model identifier requested by the client.
    pub model: String,
    /// Ordered conversation messages.
    pub messages: Vec<Message>,
    /// Whether to return server-sent event chunks.
    #[serde(default)]
    pub stream: bool,
    /// Max tokens to generate. Defers to the scheduler's
    /// `default_max_tokens` when absent. `max_completion_tokens` is
    /// accepted as the current OpenAI-compatible spelling.
    #[serde(default, alias = "max_completion_tokens")]
    pub max_tokens: Option<u32>,
    /// Sampling temperature. `0.0` (the default) selects greedy
    /// argmax — the historical behaviour. Larger values flatten the
    /// post-softmax distribution. OpenAI clients pass 0.7–1.0 here
    /// for chat.
    #[serde(default)]
    pub temperature: Option<f32>,
    /// Nucleus sampling cutoff. Keep the smallest set of tokens
    /// whose cumulative probability ≥ `top_p` before sampling.
    /// `None` disables top-p.
    #[serde(default)]
    pub top_p: Option<f32>,
    /// Keep only the `top_k` highest-logit tokens before sampling.
    /// `None` disables top-k.
    #[serde(default)]
    pub top_k: Option<u32>,
    /// PRNG seed. Same seed + same prompt + same params → same
    /// output, useful for reproducible regression tests.
    #[serde(default)]
    pub seed: Option<u64>,
    /// One or more text sequences that terminate generation. The server
    /// tokenizes these with the model tokenizer and suppresses the matched
    /// sequence from both blocking and streaming output.
    #[serde(default)]
    pub stop: Option<StopSequences>,

    // OpenAI parameters smid does not implement. They are kept as raw
    // JSON so that any value other than the "off" form is rejected with
    // the parameter name; see `unsupported_parameter`.
    /// Number of choices. Only `1` is accepted.
    #[serde(default)]
    pub n: Option<serde_json::Value>,
    /// Whether to return log probabilities. Only `false` is accepted.
    #[serde(default)]
    pub logprobs: Option<serde_json::Value>,
    /// Number of top log probabilities. Only `0` is accepted.
    #[serde(default)]
    pub top_logprobs: Option<serde_json::Value>,
    /// Tools offered to the model. Only `[]` is accepted.
    #[serde(default)]
    pub tools: Option<serde_json::Value>,
    /// Tool selection. Only `"none"` is accepted.
    #[serde(default)]
    pub tool_choice: Option<serde_json::Value>,
    /// Output format. Only `{"type": "text"}` is accepted.
    #[serde(default)]
    pub response_format: Option<serde_json::Value>,
    /// Presence penalty. Only `0` is accepted.
    #[serde(default)]
    pub presence_penalty: Option<serde_json::Value>,
    /// Frequency penalty. Only `0` is accepted.
    #[serde(default)]
    pub frequency_penalty: Option<serde_json::Value>,
    /// Per-token logit bias. Only `{}` is accepted.
    #[serde(default)]
    pub logit_bias: Option<serde_json::Value>,
    /// Streaming options. Accepted as an object; `usage` is always
    /// sent on the terminal chunk, whatever `include_usage` says.
    #[serde(default)]
    pub stream_options: Option<serde_json::Value>,
    /// Any other fields, such as vendor extensions. The server ignores them.
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

/// OpenAI accepts either a single stop string or an array of strings.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub enum StopSequences {
    /// One terminal string.
    One(String),
    /// Multiple terminal strings.
    Many(Vec<String>),
}

impl StopSequences {
    /// Borrow all configured strings in a uniform form.
    pub fn values(&self) -> Vec<&str> {
        match self {
            Self::One(value) => vec![value.as_str()],
            Self::Many(values) => values.iter().map(String::as_str).collect(),
        }
    }
}

impl ChatCompletionRequest {
    /// Validate request controls before tokenizer or scheduler work.
    pub fn validate(&self) -> Result<(), String> {
        if self.model.trim().is_empty() {
            return Err("model must not be empty".into());
        }
        if self.messages.is_empty() {
            return Err("messages must contain at least one item".into());
        }
        if self
            .messages
            .iter()
            .any(|message| message.role.trim().is_empty())
        {
            return Err("message roles must not be empty".into());
        }
        if self.max_tokens == Some(0) {
            return Err("max_tokens must be at least 1".into());
        }
        if let Some(temperature) = self.temperature {
            if !temperature.is_finite() || !(0.0..=2.0).contains(&temperature) {
                return Err("temperature must be finite and between 0 and 2".into());
            }
        }
        if let Some(top_p) = self.top_p {
            if !(top_p.is_finite() && 0.0 < top_p && top_p <= 1.0) {
                return Err("top_p must be finite and greater than 0 and at most 1".into());
            }
        }
        if self.top_k == Some(0) {
            return Err("top_k must be at least 1".into());
        }
        if let Some(stop) = &self.stop {
            let values = stop.values();
            if values.is_empty() || values.len() > 4 {
                return Err("stop must contain between 1 and 4 strings".into());
            }
            if values.iter().any(|value| value.is_empty()) {
                return Err("stop strings must not be empty".into());
            }
        }
        Ok(())
    }

    /// Find the first known OpenAI parameter that smid does not implement
    /// and that is set to something other than its accepted ("off") value.
    /// Absent and `null` parameters are accepted. Returns the parameter
    /// name and a description of the accepted value.
    pub fn unsupported_parameter(&self) -> Option<(&'static str, &'static str)> {
        use serde_json::Value;

        // Absent and `null` values are always accepted.
        let ok = |value: &Option<Value>, accepted: fn(&Value) -> bool| match value {
            Some(value) => value.is_null() || accepted(value),
            None => true,
        };
        let zero = |value: &Value| value.as_f64() == Some(0.0);
        let checks = [
            ("n", "1", ok(&self.n, |v| v.as_f64() == Some(1.0))),
            (
                "logprobs",
                "false",
                ok(&self.logprobs, |v| v.as_bool() == Some(false)),
            ),
            ("top_logprobs", "0", ok(&self.top_logprobs, zero)),
            (
                "tools",
                "[]",
                ok(&self.tools, |v| v.as_array().is_some_and(Vec::is_empty)),
            ),
            (
                "tool_choice",
                "\"none\"",
                ok(&self.tool_choice, |v| v.as_str() == Some("none")),
            ),
            (
                "response_format",
                "{\"type\": \"text\"}",
                ok(&self.response_format, |v| {
                    v.get("type").and_then(Value::as_str) == Some("text")
                }),
            ),
            ("presence_penalty", "0", ok(&self.presence_penalty, zero)),
            ("frequency_penalty", "0", ok(&self.frequency_penalty, zero)),
            (
                "logit_bias",
                "{}",
                ok(&self.logit_bias, |v| {
                    v.as_object().is_some_and(serde_json::Map::is_empty)
                }),
            ),
            (
                "stream_options",
                "an object such as {\"include_usage\": true}",
                ok(&self.stream_options, Value::is_object),
            ),
        ];
        checks
            .into_iter()
            .find(|(_, _, accepted)| !accepted)
            .map(|(name, expected, _)| (name, expected))
    }
}

/// Chat message.
#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct Message {
    /// Message role such as `system`, `user`, or `assistant`.
    pub role: String,
    /// Message text.
    pub content: String,
}

/// `POST /v1/chat/completions` response.
#[derive(Debug, Serialize)]
pub struct ChatCompletionResponse {
    /// Unique completion identifier.
    pub id: String,
    /// OpenAI object type (`"chat.completion"`).
    pub object: String,
    /// Unix timestamp in seconds when the completion was created.
    pub created: u64,
    /// Model that produced the completion.
    pub model: String,
    /// Generated choices.
    pub choices: Vec<Choice>,
    /// Exact token accounting for this request.
    pub usage: Usage,
}

/// OpenAI-compatible token usage.
#[derive(Debug, Serialize)]
pub struct Usage {
    /// Number of input tokens after chat-template rendering.
    pub prompt_tokens: u32,
    /// Number of tokens generated by the model, including terminal tokens.
    pub completion_tokens: u32,
    /// Prompt plus completion tokens.
    pub total_tokens: u32,
}

/// A single completion choice.
#[derive(Debug, Serialize)]
pub struct Choice {
    /// Zero-based choice index.
    pub index: u32,
    /// Generated assistant message.
    pub message: Message,
    /// Log probabilities (always `null` as smid does not return them).
    pub logprobs: Option<serde_json::Value>,
    /// Why generation stopped.
    pub finish_reason: Option<String>,
}

/// SSE chunk for streaming chat completions.
#[derive(Debug, Serialize)]
pub struct ChatCompletionChunk {
    /// Unique completion identifier shared by all chunks.
    pub id: String,
    /// OpenAI object type (`"chat.completion.chunk"`).
    pub object: String,
    /// Unix timestamp in seconds when the stream was created.
    pub created: u64,
    /// Model producing the stream.
    pub model: String,
    /// Incremental choices.
    pub choices: Vec<ChunkChoice>,
    /// Present on the terminal chunk with exact scheduler counts.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub usage: Option<Usage>,
}

/// A single choice inside a streaming chunk.
#[derive(Debug, Serialize)]
pub struct ChunkChoice {
    /// Zero-based choice index.
    pub index: u32,
    /// Incremental message content.
    pub delta: DeltaMessage,
    /// Why generation stopped, present on the terminal chunk.
    pub finish_reason: Option<String>,
}

/// Delta message for streaming.
#[derive(Debug, Serialize)]
pub struct DeltaMessage {
    /// Assistant role, normally present only in the first chunk.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    /// Newly generated text fragment.
    pub content: Option<String>,
}

/// `POST /smid/validate-fingerprint` request.
#[derive(Debug, Deserialize)]
pub struct ValidateFingerprintRequest {
    /// Expected output hashes: sample_id -> blake3 hex hash.
    pub expected_hashes: std::collections::HashMap<String, String>,
    /// Runtime outputs to validate.
    pub outputs: Vec<SampleOutput>,
    /// Maximum allowed divergence.
    pub divergence_threshold: f64,
}

/// Single output for validation.
#[derive(Debug, Deserialize)]
pub struct SampleOutput {
    /// Stable identifier for the evaluated sample.
    pub sample_id: String,
    /// Text produced by the runtime.
    pub output_text: String,
}

/// `POST /smid/validate-fingerprint` response.
#[derive(Debug, Serialize)]
pub struct ValidateFingerprintResponse {
    /// Whether all outputs satisfied the requested threshold.
    pub passed: bool,
    /// Largest observed output divergence.
    pub max_divergence: f64,
    /// Number of expected samples missing from the request.
    pub missing_samples: usize,
    /// Number of samples whose fingerprints differed.
    pub mismatched_samples: usize,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request_json(extra: serde_json::Value) -> serde_json::Value {
        let mut request = serde_json::json!({
            "model": "test",
            "messages": [{"role": "user", "content": "hello"}]
        });
        request.as_object_mut().unwrap().extend(
            extra
                .as_object()
                .expect("test extra must be an object")
                .clone(),
        );
        request
    }

    #[test]
    fn accepts_max_completion_tokens_alias() {
        let request: ChatCompletionRequest =
            serde_json::from_value(request_json(serde_json::json!({
                "max_completion_tokens": 17
            })))
            .unwrap();
        assert_eq!(request.max_tokens, Some(17));
        assert!(request.validate().is_ok());
    }

    #[test]
    fn rejects_invalid_generation_controls() {
        for extra in [
            serde_json::json!({"max_tokens": 0}),
            serde_json::json!({"temperature": -0.1}),
            serde_json::json!({"temperature": 2.1}),
            serde_json::json!({"top_p": 0.0}),
            serde_json::json!({"top_p": 1.1}),
            serde_json::json!({"top_k": 0}),
        ] {
            let request: ChatCompletionRequest =
                serde_json::from_value(request_json(extra.clone())).unwrap();
            assert!(request.validate().is_err(), "accepted invalid {extra}");
        }
    }

    #[test]
    fn rejects_empty_model_messages_and_roles() {
        for request in [
            serde_json::json!({"model": "", "messages": [{"role": "user", "content": "x"}]}),
            serde_json::json!({"model": "test", "messages": []}),
            serde_json::json!({"model": "test", "messages": [{"role": "", "content": "x"}]}),
        ] {
            let request: ChatCompletionRequest = serde_json::from_value(request).unwrap();
            assert!(request.validate().is_err());
        }
    }

    #[test]
    fn parses_and_validates_stop_strings() {
        for stop in [serde_json::json!("END"), serde_json::json!(["END", "STOP"])] {
            let request: ChatCompletionRequest =
                serde_json::from_value(request_json(serde_json::json!({"stop": stop}))).unwrap();
            assert!(request.validate().is_ok());
        }
        for stop in [
            serde_json::json!(""),
            serde_json::json!([]),
            serde_json::json!(["a", "b", "c", "d", "e"]),
        ] {
            let request: ChatCompletionRequest =
                serde_json::from_value(request_json(serde_json::json!({"stop": stop}))).unwrap();
            assert!(request.validate().is_err());
        }
    }

    #[test]
    fn choice_serializes_logprobs_null() {
        let choice = Choice {
            index: 0,
            message: Message {
                role: "assistant".into(),
                content: "hi".into(),
            },
            logprobs: None,
            finish_reason: Some("stop".into()),
        };
        let value = serde_json::to_value(&choice).unwrap();
        let obj = value.as_object().unwrap();
        assert!(obj.contains_key("logprobs"));
        assert!(obj["logprobs"].is_null());
    }

    #[test]
    fn delta_message_omits_none_role() {
        let first = serde_json::to_value(&DeltaMessage {
            role: Some("assistant".into()),
            content: Some("hi".into()),
        })
        .unwrap();
        assert_eq!(first["role"], "assistant");

        let later = serde_json::to_value(&DeltaMessage {
            role: None,
            content: Some("!".into()),
        })
        .unwrap();
        assert!(!later.as_object().unwrap().contains_key("role"));
    }
}
