//! Typed suggestion contracts (brief §3: "JSON contracts with schemas").
//!
//! Each advisory task has (a) a serde type the response must parse into and
//! (b) a JSON schema sent to the API as a structured-output constraint
//! (`output_config.format`), so the model literally cannot return a shape
//! we don't expect. Schemas follow the structured-outputs restrictions:
//! `additionalProperties: false` on every object, no numeric bounds.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

// ------------------------------------------------------- BOM classification

/// One classification suggestion for a raw BOM line.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BomClassification {
    /// The (possibly pseudonymized) reference this suggestion is for.
    pub reference: String,
    /// FIDES family code (ECIC, ECRE, ...), or "UNKNOWN" if undecidable.
    pub family: String,
    /// Suggested subtype catalogue code, empty if undecidable.
    pub subtype: String,
    /// Suggested appendix/secondary code, empty if not applicable.
    pub appendix: String,
    /// "high" | "medium" | "low".
    pub confidence: String,
    /// One-sentence reasoning (shown to the reviewer).
    pub rationale: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BomClassificationSuggestions {
    pub items: Vec<BomClassification>,
}

pub fn bom_classification_schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["items"],
        "properties": {
            "items": {
                "type": "array",
                "items": {
                    "type": "object",
                    "additionalProperties": false,
                    "required": ["reference", "family", "subtype", "appendix", "confidence", "rationale"],
                    "properties": {
                        "reference": {"type": "string"},
                        "family": {"type": "string"},
                        "subtype": {"type": "string"},
                        "appendix": {"type": "string"},
                        "confidence": {"type": "string", "enum": ["high", "medium", "low"]},
                        "rationale": {"type": "string"}
                    }
                }
            }
        }
    })
}

// -------------------------------------------------- failure-mode suggestions

/// A suggested cause to add under an existing failure mode (or a new mode
/// under an existing function). Each suggestion has a stable `id` the user
/// quotes in `fmea accept`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SuggestedCause {
    /// Stable id for the accept step (e.g. "S1").
    pub id: String,
    /// Existing function id this belongs to.
    pub function_id: String,
    /// Failure-mode name: an existing mode's name to extend it, or a new one.
    pub mode_name: String,
    /// Effect text (used only if the mode is new).
    pub effect: String,
    /// Suggested severity 1-10 (used only if the mode is new; the analyst
    /// re-judges it at accept time).
    pub severity_hint: u8,
    pub cause_name: String,
    /// Linked component references with failure-mode shares (sum ≤ 1 per
    /// component across causes; from the reference catalogue when known).
    pub components: Vec<SuggestedShare>,
    /// Suggested detection rating 1-10 (analyst re-judges at accept time).
    pub detection_hint: u8,
    pub rationale: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SuggestedShare {
    pub reference: String,
    pub share: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FailureModeSuggestions {
    pub suggestions: Vec<SuggestedCause>,
}

pub fn failure_mode_schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["suggestions"],
        "properties": {
            "suggestions": {
                "type": "array",
                "items": {
                    "type": "object",
                    "additionalProperties": false,
                    "required": ["id", "function_id", "mode_name", "effect", "severity_hint",
                                 "cause_name", "components", "detection_hint", "rationale"],
                    "properties": {
                        "id": {"type": "string"},
                        "function_id": {"type": "string"},
                        "mode_name": {"type": "string"},
                        "effect": {"type": "string"},
                        "severity_hint": {"type": "integer"},
                        "cause_name": {"type": "string"},
                        "components": {
                            "type": "array",
                            "items": {
                                "type": "object",
                                "additionalProperties": false,
                                "required": ["reference", "share"],
                                "properties": {
                                    "reference": {"type": "string"},
                                    "share": {"type": "number"}
                                }
                            }
                        },
                        "detection_hint": {"type": "integer"},
                        "rationale": {"type": "string"}
                    }
                }
            }
        }
    })
}

// --------------------------------------------------------- coverage critique

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CritiqueFinding {
    /// "gap" | "warning" | "info".
    pub severity: String,
    /// What the finding is about (function id, mode id, component ref, ...).
    pub subject: String,
    pub description: String,
    pub recommendation: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CoverageCritique {
    pub findings: Vec<CritiqueFinding>,
}

pub fn critique_schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["findings"],
        "properties": {
            "findings": {
                "type": "array",
                "items": {
                    "type": "object",
                    "additionalProperties": false,
                    "required": ["severity", "subject", "description", "recommendation"],
                    "properties": {
                        "severity": {"type": "string", "enum": ["gap", "warning", "info"]},
                        "subject": {"type": "string"},
                        "description": {"type": "string"},
                        "recommendation": {"type": "string"}
                    }
                }
            }
        }
    })
}
