//! Mission (life) profile — Guide section II.2
//! (FIDES 2009).
//!
//! A profile is an arbitrary list of phases whose calendar times sum to one
//! year (8760 h, FIDES 2009), plus the project-level process factors and the
//! induced-factor specifications (imposed or detailed methods). Nothing here
//! is tied to any particular profile shape (genericity directive).

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::units::{Celsius, DeltaT, Grms, Hours, RelativeHumidity};

/// Hours in a non-leap calendar year (FIDES 2009).
pub const HOURS_PER_YEAR: f64 = 8760.0;

/// Saline pollution level (Guide section 2.8, FIDES 2009;
/// factor values Π_sal on the family sheets, e.g. FIDES 2009).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum SalinePollution {
    Low,
    High,
}

/// Environmental pollution level (Π_envir: low 1 / moderate 1.5 / high 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum EnvironmentalPollution {
    Low,
    Moderate,
    High,
}

/// Application-zone pollution level (Π_zone: low 1 / moderate 2 / high 4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum ApplicationPollution {
    Low,
    Moderate,
    High,
}

/// Product protection level (Π_prot: hermetic 0 / non-hermetic 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum ProtectionLevel {
    Hermetic,
    NonHermetic,
}

/// Thermal-cycling description of one phase (Guide section 2.5,
/// FIDES 2009).
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct ThermalCycling {
    /// ΔT_cycling — thermal amplitude of the cycle (°C).
    pub delta_t: DeltaT,
    /// θ_cy — cycle duration (hours).
    pub cycle_duration: Hours,
    /// N_annual-cy — number of cycles associated with this phase over a year.
    pub cycles_per_year: f64,
    /// T_max-cycling — maximum board temperature during the cycle (°C).
    pub t_max: Celsius,
}

/// One life-profile phase (all per-phase environmental inputs of the family
/// sheets' "Information about the life profile" blocks, e.g.
/// FIDES 2009).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Phase {
    pub name: String,
    /// ON (operating) or OFF (dormant). Drives which stress factors apply
    /// (thermal/thermo-electrical are operating-only; humidity is
    /// non-operating-only for most families — SPEC-CALC section 6).
    pub operating: bool,
    /// t_annual — calendar time of this phase over the year (hours).
    pub calendar_time: Hours,
    /// T_board-ambient — average board/ambient temperature (°C).
    pub ambient_temperature: Celsius,
    pub cycling: ThermalCycling,
    /// RH_ambient (%).
    pub relative_humidity: RelativeHumidity,
    /// G_RMS random vibration amplitude.
    pub vibration: Grms,
    pub saline: SalinePollution,
    pub environmental: EnvironmentalPollution,
    pub application_pollution: ApplicationPollution,
    pub protection: ProtectionLevel,
}

/// Grade of one Π_application criterion for one phase: 0 favourable,
/// 1 moderate, 2 unfavourable (FIDES 2009).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum CriterionGrade {
    Favourable,
    Moderate,
    Unfavourable,
}

/// The eight Π_application criteria in the Guide's fixed order with their
/// overstress weights P_OS (FIDES 2009, Table 1; Σ weights = 66).
pub const PI_APPLICATION_WEIGHTS: [(&str, f64); 8] = [
    ("User type in the phase considered", 20.0),
    ("User qualification level in the phase considered", 10.0),
    ("System mobility", 4.0),
    ("Product manipulation", 15.0),
    ("Type of electrical network for the system", 4.0),
    ("Product exposure to human activity", 8.0),
    ("Product exposure to machine disturbances", 3.0),
    ("Product exposure to the weather", 2.0),
];

/// Π_application specification: an imposed per-phase value, or the detailed
/// grading method (FIDES 2009).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum PiApplicationSpec {
    /// One imposed Π_application value per phase (same length as `phases`).
    Imposed(Vec<f64>),
    /// Detailed method: for each of the 8 criteria (Guide order, see
    /// [`PI_APPLICATION_WEIGHTS`]), one grade per phase.
    /// Outer index = criterion (must be 8), inner = phase.
    Detailed(Vec<Vec<CriterionGrade>>),
}

/// Satisfaction level of one ruggedising recommendation
/// (FIDES 2009): N1 not applied.. N4 fully applied (marks 0..3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum RuggedisingMark {
    N1,
    N2,
    N3,
    N4,
}

impl RuggedisingMark {
    /// Mark value per the FIDES 2009 table (N1→0.. N4→3).
    pub fn mark(self) -> f64 {
        match self {
            RuggedisingMark::N1 => 0.0,
            RuggedisingMark::N2 => 1.0,
            RuggedisingMark::N3 => 2.0,
            RuggedisingMark::N4 => 3.0,
        }
    }
}

/// The sixteen ruggedising recommendation weights in the Guide's sheet order
/// (FIDES 2009; Σ = 75, best-case score 3·75 = 225). Reference data for
/// building [`RuggedisingAnswer`] lists; the engine consumes the explicit
/// per-answer weights, so any source ordering works.
pub const RUGGEDISING_WEIGHTS: [f64; 16] = [
    7.0, 7.0, 7.0, 4.0, 4.0, 4.0, 7.0, 4.0, 4.0, 4.0, 4.0, 4.0, 4.0, 4.0, 4.0, 3.0,
];

/// One answered ruggedising recommendation: its Guide weight and the
/// satisfaction mark (`None` = not applicable, removed from both sums per
/// the FIDES 2009 note).
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct RuggedisingAnswer {
    pub weight: f64,
    pub mark: Option<RuggedisingMark>,
}

/// Π_ruggedising specification: imposed value (Guide default 1.7 when not
/// evaluated) or the detailed method with explicit per-recommendation
/// weights (ordering-independent — genericity directive).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum PiRuggedisingSpec {
    Imposed(f64),
    Detailed(Vec<RuggedisingAnswer>),
}

/// Project-level process factors (SPEC-CALC section 3).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct ProcessFactors {
    /// Π_Process, taken as an input value in Phase 1
    /// (FIDES 2009; range 1..=8, default 4.0).
    pub pi_process: f64,
}

/// A complete mission profile: phases + induced-factor specs + process
/// factors. Validation (sum = 8760 h, domain checks) happens in the engine
/// so it can return its typed errors; this struct is plain data.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct MissionProfile {
    pub name: String,
    pub phases: Vec<Phase>,
    pub pi_application: PiApplicationSpec,
    pub pi_ruggedising: PiRuggedisingSpec,
    pub process: ProcessFactors,
}
