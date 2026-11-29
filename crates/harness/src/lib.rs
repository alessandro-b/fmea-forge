//! harness — AI advisory layer (Phase 3, brief §3).
//!
//! Hard rules enforced by construction:
//!
//! 1. **Suggestions only.** This crate produces suggestion documents that a
//!    human reviews and explicitly accepts. It is not a dependency of
//!    `fides-core` or `fmea-core`, so nothing AI-generated can enter the
//!    calculation path. Accepted content is marked
//!    `Provenance::AiSuggestedAccepted` forever.
//! 2. **Typed contracts.** Every model response is constrained by a JSON
//!    schema (API structured outputs) and re-validated locally with serde.
//!    A response that does not parse is an error, never partial data.
//! 3. **Confidentiality at the boundary.** Project data passes through
//!    [`redaction`] before any prompt is built: `Open` sends full data,
//!    `Restricted` sends only generic component categories (pseudonymized
//!    references, no free text), `Sealed` disables the harness entirely.

pub mod advisor;
pub mod contracts;
pub mod error;
pub mod provider;
pub mod redaction;

pub use error::HarnessError;
pub use provider::{AnthropicProvider, CompletionRequest, MockProvider, Provider};
