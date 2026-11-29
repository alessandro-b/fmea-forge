//! Typed engine errors (brief §4.2: out-of-domain inputs must return a typed
//! error, never a silently extrapolated number; §5 DoD: errors via thiserror).

use thiserror::Error;

/// Which validity domain was violated (bounds per SPEC-CALC §2, from
/// FIDES 2009).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DomainQuantity {
    /// −55 °C ≤ T_ambient ≤ +125 °C (FIDES 2009).
    AmbientTemperature,
    /// ΔT_cycling ≤ 180 °C (FIDES 2009).
    CyclingAmplitude,
    /// T_max_cycling ≤ 125 °C (FIDES 2009).
    CyclingMaxTemperature,
    /// 0 % ≤ RH ≤ 100 % (FIDES 2009).
    RelativeHumidity,
    /// G_RMS ≤ 20 Grms = 40·G_RMS0 (FIDES 2009; Guide typo resolved in
    /// docs/discrepancies/002).
    Vibration,
}

#[derive(Debug, Error, PartialEq)]
pub enum EngineError {
    #[error("mission profile has no phases")]
    EmptyProfile,

    #[error(
        "phase calendar times must sum to one year (8760 h), got {sum} h \
         (tolerance ±0.5 h; FIDES 2009)"
    )]
    PhaseHoursSum { sum: f64 },

    #[error("phase '{phase}': non-positive or non-finite input {what}: {value}")]
    BadPhaseValue {
        phase: String,
        what: &'static str,
        value: f64,
    },

    #[error(
        "phase '{phase}': {quantity:?} = {value} outside the Guide validity \
         domain [{min}, {max}] (SPEC-CALC section 2)"
    )]
    OutOfDomain {
        phase: String,
        quantity: DomainQuantity,
        value: f64,
        min: f64,
        max: f64,
    },

    #[error("pi_application: imposed values count {got} != phase count {phases}")]
    PiApplicationLength { got: usize, phases: usize },

    #[error("pi_application detailed: expected 8 criteria, got {got}")]
    PiApplicationCriteria { got: usize },

    #[error("pi_application detailed: criterion {criterion} has {got} grades, expected {phases}")]
    PiApplicationGrades {
        criterion: usize,
        got: usize,
        phases: usize,
    },

    #[error("pi_application: value {value} must be finite and >= 1")]
    PiApplicationValue { value: f64 },

    #[error("pi_ruggedising detailed: every recommendation is marked not-applicable")]
    PiRuggedisingAllNotApplicable,

    #[error("pi_ruggedising: imposed value {value} must be finite and >= 1")]
    PiRuggedisingValue { value: f64 },

    #[error(
        "pi_process = {value} outside the Guide range [1, 8] \
         (FIDES 2009)"
    )]
    PiProcessRange { value: f64 },

    #[error(
        "pi_process_asic = {value} outside the Guide range [1, 4] \
         (FIDES 2009)"
    )]
    PiProcessAsicRange { value: f64 },

    #[error("component '{reference}': unknown {family} subtype code '{code}'")]
    UnknownSubtype {
        reference: String,
        family: &'static str,
        code: String,
    },

    #[error(
        "component '{reference}': Np = {pins} outside the case '{code}' \
         validity range [{min}, {max}] (FIDES 2009)"
    )]
    PinsOutOfRange {
        reference: String,
        code: String,
        pins: u32,
        min: u32,
        max: u32,
    },

    #[error("component '{reference}': per-phase override references phase index {index}, profile has {phases} phases")]
    OverridePhase {
        reference: String,
        index: usize,
        phases: usize,
    },

    #[error("component '{reference}': QA/RA grade {value} outside 0..=3 (FIDES 2009)")]
    GradeRange { reference: String, value: u8 },

    #[error("component '{reference}': epsilon {value} outside 1..=4 (FIDES 2009)")]
    EpsilonRange { reference: String, value: u8 },

    #[error(
        "component '{reference}': active part with evaluated quality requires \
         RA_component (FIDES 2009)"
    )]
    MissingRaComponent { reference: String },

    #[error("component '{reference}': {what} = {value} must be finite and >= 0")]
    BadComponentValue {
        reference: String,
        what: &'static str,
        value: f64,
    },

    #[error("component '{reference}': {what} must be >= 1, got {value}")]
    BadComponentCount {
        reference: String,
        what: &'static str,
        value: u32,
    },
}
