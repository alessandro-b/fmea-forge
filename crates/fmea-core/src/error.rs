//! Typed FMEA-computation errors (thiserror, brief §5 rules).

use thiserror::Error;

#[derive(Debug, Error, PartialEq)]
pub enum FmeaError {
    #[error("FMEA definition schema '{got}' unsupported (expected 'fmea/v1')")]
    Schema { got: String },

    #[error("duplicate id '{id}' among {what}")]
    DuplicateId { what: &'static str, id: String },

    #[error("{what} '{id}' references unknown {target} '{reference}'")]
    DanglingReference {
        what: &'static str,
        id: String,
        target: &'static str,
        reference: String,
    },

    #[error("cause '{id}': component share {share} outside (0, 1]")]
    ShareRange { id: String, share: f64 },

    #[error("cause '{id}': no component links (Occurrence cannot be derived without a lambda)")]
    NoComponents { id: String },

    #[error("rating {value} outside 1..=10 for {what} '{id}'")]
    RatingRange {
        what: &'static str,
        id: String,
        value: u8,
    },

    #[error("occurrence mapping: service_life_hours {value} must be finite and > 0")]
    ServiceLife { value: f64 },

    #[error(
        "occurrence mapping: thresholds must list classes 2..=10 exactly once, \
         in descending class order with strictly decreasing ppm (see \
         docs/lambda-to-occurrence.md); problem near entry {index}"
    )]
    Thresholds { index: usize },

    #[error(transparent)]
    Fmeda(#[from] crate::fmeda::FmedaError),
}
