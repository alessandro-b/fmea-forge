//! FMEA tree data model (Phase 2, brief §1/§3): functional blocks →
//! functions → failure modes → causes, with severity/detection supplied by
//! the analyst and **Occurrence derived from the computed λ** through the
//! project's documented mapping (never subjective voting).
//!
//! Plain data only; the derivation math lives in `fmea-core`.

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

/// Where a row of analysis content came from (brief §3; the AI variants
/// arrive in Phase 3, the schema carries them from day one).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum Provenance {
    #[default]
    Human,
    AiSuggestedAccepted,
    DerivedFromLambda,
}

/// 1..=10 rating (severity and detection are analyst judgements; occurrence
/// is derived and stored as a result, not an input).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(transparent))]
pub struct Rating(pub u8);

/// A functional block of the design (e.g. "Power supply", "CAN interface").
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct FunctionalBlock {
    /// Stable identifier (unique within the project, analyst-chosen).
    pub id: String,
    pub name: String,
    #[cfg_attr(feature = "serde", serde(default))]
    pub description: String,
}

/// A function delivered by a block.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Function {
    pub id: String,
    pub block_id: String,
    pub name: String,
}

/// A failure mode of a function, with its effect and severity.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct FailureMode {
    pub id: String,
    pub function_id: String,
    pub name: String,
    pub effect: String,
    /// Severity of the effect (analyst judgement, 1..=10).
    pub severity: Rating,
}

/// Link from a cause to a BOM component: the fraction of that component's
/// λ attributed to this cause (a failure-mode share from the distribution
/// catalogue, or 1.0 for "any failure of this part causes it").
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct ComponentShare {
    /// BOM `reference` of the component.
    pub reference: String,
    /// Fraction of the component λ_total, 0 < share ≤ 1.
    pub share: f64,
}

/// FMEDA safety classification of one failure-mode entry
/// (docs/fmeda-spec.md §1; vocabulary from the reference FMEDA workbook and
/// ISO 26262-5 Annex C).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum FmedaClass {
    /// Safe, undetected — latent (SU).
    #[cfg_attr(feature = "serde", serde(rename = "SU"))]
    SafeUndetected,
    /// Safe, detected with coverage O (SD): undetected part (1−O) is latent.
    #[cfg_attr(feature = "serde", serde(rename = "SD"))]
    SafeDetected,
    /// Dangerous, detected with coverage O (DD): residual part (1−O) counts
    /// as single-point/residual.
    #[cfg_attr(feature = "serde", serde(rename = "DD"))]
    DangerousDetected,
    /// Dangerous, undetected (DU): single-point fault.
    #[cfg_attr(feature = "serde", serde(rename = "DU"))]
    DangerousUndetected,
}

/// Optional FMEDA annotation on a cause.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct CauseFmeda {
    pub classification: FmedaClass,
    /// Fault coverage O ∈ [0,1]; required for SD/DD.
    #[cfg_attr(feature = "serde", serde(default))]
    pub coverage: Option<f64>,
    /// Detection/safety mechanism name (free text).
    #[cfg_attr(feature = "serde", serde(default))]
    pub mechanism: String,
}

/// ASIL of the safety goal the FMEDA is computed against.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum Asil {
    B,
    C,
    D,
}

/// One declared mission/safety-mechanism dual-point pair for the PMHF
/// second-order term (ISO 26262-10 §8.3.3 simplified formula).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct DualPointPair {
    pub name: String,
    pub mission_dpf_fit: f64,
    pub sm_dpf_latent_fit: f64,
}

/// Project-level FMEDA configuration (optional section of `fmea/v1`).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct FmedaConfig {
    #[cfg_attr(feature = "serde", serde(default))]
    pub asil: Option<Asil>,
    /// Vehicle lifetime T for the PMHF dual-point term (hours).
    #[cfg_attr(feature = "serde", serde(default))]
    pub lifetime_hours: Option<f64>,
    #[cfg_attr(feature = "serde", serde(default))]
    pub dual_points: Vec<DualPointPair>,
}

/// A cause of a failure mode, tied to the hardware that produces it.
/// Its λ is Σ over links of (component λ_total × share); Occurrence is
/// derived from that λ.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Cause {
    pub id: String,
    pub mode_id: String,
    pub name: String,
    pub components: Vec<ComponentShare>,
    #[cfg_attr(feature = "serde", serde(default))]
    pub prevention_control: String,
    #[cfg_attr(feature = "serde", serde(default))]
    pub detection_control: String,
    /// Detection rating of the control (analyst judgement, 1..=10).
    pub detection: Rating,
    #[cfg_attr(feature = "serde", serde(default))]
    pub provenance: Provenance,
    /// FMEDA safety classification (Phase 4); absent = out of FMEDA scope.
    #[cfg_attr(feature = "serde", serde(default))]
    pub fmeda: Option<CauseFmeda>,
}

/// The λ→Occurrence mapping configuration — MANDATORY project data, echoed
/// verbatim in every export so the derivation is auditable (brief §1:
/// "documented λ→O mapping"). See `docs/lambda-to-occurrence.md`.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct OccurrenceMapping {
    /// Service life used to convert a calendar failure rate into a
    /// probability of failure over the product life (hours).
    pub service_life_hours: f64,
    /// Class thresholds as (occurrence_class, min_ppm_over_life), checked
    /// from the highest class down; below every threshold → class 1.
    /// Must be strictly decreasing in ppm as classes ascend... i.e. the
    /// list is ordered by descending class and descending threshold.
    pub thresholds: Vec<(u8, f64)>,
    /// Free-text pointer to the company rule this mapping encodes
    /// (handbook section, procedure id, ...). Stored and exported.
    pub source: String,
}

/// The whole FMEA definition as authored (wire schema `fmea/v1`).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct FmeaDefinition {
    pub schema: String,
    pub occurrence_mapping: OccurrenceMapping,
    /// Optional FMEDA configuration (Phase 4, docs/fmeda-spec.md).
    #[cfg_attr(feature = "serde", serde(default))]
    pub fmeda: Option<FmedaConfig>,
    pub blocks: Vec<FunctionalBlock>,
    pub functions: Vec<Function>,
    pub failure_modes: Vec<FailureMode>,
    pub causes: Vec<Cause>,
}
