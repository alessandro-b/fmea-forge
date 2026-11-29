//! Typed harness errors.

use thiserror::Error;

#[derive(Debug, Error)]
pub enum HarnessError {
    #[error(
        "project confidentiality is 'sealed' — the AI harness is disabled for this project \
         (brief §2.5); no data leaves the machine"
    )]
    Sealed,

    #[error("ANTHROPIC_API_KEY is not set — export it to use the AI harness")]
    MissingApiKey,

    #[error("API request failed: {0}")]
    Http(String),

    #[error("the model declined the request (stop_reason=refusal, category={category:?})")]
    Refusal { category: Option<String> },

    #[error("unexpected API response shape: {0}")]
    ResponseShape(String),

    #[error("model output did not match the {contract} contract after retry: {detail}")]
    ContractViolation {
        contract: &'static str,
        detail: String,
    },

    #[error("suggestion id '{0}' not found in the suggestions file")]
    UnknownSuggestion(String),
}
