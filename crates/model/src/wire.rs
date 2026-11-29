//! Wire (file) schema for the mission-profile YAML — the on-disk format the
//! CLI reads and the golden suite shares. Mirrors
//! `reference/mission-profile-example.yaml` (schema `mission-profile/v1`).
//!
//! Serde-gated: only builds with the `serde` feature, so the engine build
//! never sees it. Conversion into the engine-facing [`MissionProfile`] is
//! plain data shuffling — no computation.

#![cfg(feature = "serde")]

use serde::{Deserialize, Serialize};

use crate::profile::{
    ApplicationPollution, CriterionGrade, EnvironmentalPollution, MissionProfile, Phase,
    PiApplicationSpec, PiRuggedisingSpec, ProcessFactors, ProtectionLevel, RuggedisingMark,
    SalinePollution, ThermalCycling,
};
use crate::units::{Celsius, DeltaT, Grms, Hours, RelativeHumidity};

#[derive(Debug, Serialize, Deserialize)]
pub struct ProfileFile {
    pub schema: String,
    pub name: String,
    pub process: ProcessSection,
    pub phases: Vec<PhaseSection>,
    pub pi_application: PiApplicationSection,
    pub pi_ruggedising: PiRuggedisingSection,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ProcessSection {
    pub pi_process: f64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct PhaseSection {
    pub name: String,
    /// "ON" / "OFF" (case-insensitive).
    pub on_off: String,
    pub calendar_time_h: f64,
    pub ambient_temperature_c: f64,
    pub thermal_cycling: CyclingSection,
    pub relative_humidity_pct: f64,
    pub random_vibration_grms: f64,
    pub saline_pollution: PollutionWord,
    pub environmental_pollution: PollutionWord,
    pub application_pollution: PollutionWord,
    pub protection_level: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CyclingSection {
    pub delta_t_c: f64,
    pub cycle_duration_h: f64,
    pub cycles_per_phase: f64,
    pub t_max_cycling_c: f64,
}

/// Pollution levels accept the Guide wording ("Low"/"Weak", "Moderate",
/// "High"/"Strong").
#[derive(Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub enum PollutionWord {
    Word(String),
}

impl PollutionWord {
    fn level(&self) -> Result<u8, String> {
        let PollutionWord::Word(w) = self;
        match w.to_ascii_lowercase().as_str() {
            "low" | "weak" => Ok(0),
            "moderate" => Ok(1),
            "high" | "strong" => Ok(2),
            other => Err(format!("unknown pollution level '{other}'")),
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "method", rename_all = "lowercase")]
pub enum PiApplicationSection {
    Imposed {
        /// One value per phase.
        values: Vec<f64>,
    },
    Detailed {
        /// The 8 Guide criteria in order; `grades_per_phase` holds 0/1/2.
        criteria: Vec<CriterionSection>,
    },
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CriterionSection {
    pub name: String,
    pub grades_per_phase: Vec<u8>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "method", rename_all = "lowercase")]
pub enum PiRuggedisingSection {
    Imposed {
        value: f64,
    },
    Detailed {
        recommendations: Vec<RecommendationSection>,
    },
}

#[derive(Debug, Serialize, Deserialize)]
pub struct RecommendationSection {
    #[allow(dead_code)]
    pub name: Option<String>,
    /// Guide weight of this recommendation (FIDES 2009 table).
    pub weight: f64,
    /// "N1".."N4", or "NA" for not applicable.
    pub level: String,
}

impl ProfileFile {
    /// Convert into the engine-facing profile. String-level validation only;
    /// numeric/domain validation is the engine's job (typed errors).
    pub fn into_mission_profile(self) -> Result<MissionProfile, String> {
        let mut phases = Vec::with_capacity(self.phases.len());
        for p in self.phases {
            let operating = match p.on_off.to_ascii_uppercase().as_str() {
                "ON" => true,
                "OFF" => false,
                other => {
                    return Err(format!(
                        "phase '{}': on_off must be ON/OFF, got '{other}'",
                        p.name
                    ))
                }
            };
            let protection = match p.protection_level.to_ascii_lowercase().as_str() {
                "hermetic" => ProtectionLevel::Hermetic,
                "non hermetic" | "non-hermetic" => ProtectionLevel::NonHermetic,
                other => return Err(format!("phase '{}': unknown protection '{other}'", p.name)),
            };
            phases.push(Phase {
                name: p.name.clone(),
                operating,
                calendar_time: Hours(p.calendar_time_h),
                ambient_temperature: Celsius(p.ambient_temperature_c),
                cycling: ThermalCycling {
                    delta_t: DeltaT(p.thermal_cycling.delta_t_c),
                    cycle_duration: Hours(p.thermal_cycling.cycle_duration_h),
                    cycles_per_year: p.thermal_cycling.cycles_per_phase,
                    t_max: Celsius(p.thermal_cycling.t_max_cycling_c),
                },
                relative_humidity: RelativeHumidity(p.relative_humidity_pct),
                vibration: Grms(p.random_vibration_grms),
                saline: match p
                    .saline_pollution
                    .level()
                    .map_err(|e| format!("phase '{}': {e}", p.name))?
                {
                    0 => SalinePollution::Low,
                    _ => SalinePollution::High,
                },
                environmental: match p
                    .environmental_pollution
                    .level()
                    .map_err(|e| format!("phase '{}': {e}", p.name))?
                {
                    0 => EnvironmentalPollution::Low,
                    1 => EnvironmentalPollution::Moderate,
                    _ => EnvironmentalPollution::High,
                },
                application_pollution: match p
                    .application_pollution
                    .level()
                    .map_err(|e| format!("phase '{}': {e}", p.name))?
                {
                    0 => ApplicationPollution::Low,
                    1 => ApplicationPollution::Moderate,
                    _ => ApplicationPollution::High,
                },
                protection,
            });
        }

        let pi_application = match self.pi_application {
            PiApplicationSection::Imposed { values } => PiApplicationSpec::Imposed(values),
            PiApplicationSection::Detailed { criteria } => {
                let mut grids = Vec::with_capacity(criteria.len());
                for c in criteria {
                    let grades = c
                        .grades_per_phase
                        .iter()
                        .map(|&g| match g {
                            0 => Ok(CriterionGrade::Favourable),
                            1 => Ok(CriterionGrade::Moderate),
                            2 => Ok(CriterionGrade::Unfavourable),
                            other => Err(format!(
                                "criterion '{}': grade {other} not in 0..=2",
                                c.name
                            )),
                        })
                        .collect::<Result<Vec<_>, _>>()?;
                    grids.push(grades);
                }
                PiApplicationSpec::Detailed(grids)
            }
        };

        let pi_ruggedising = match self.pi_ruggedising {
            PiRuggedisingSection::Imposed { value } => PiRuggedisingSpec::Imposed(value),
            PiRuggedisingSection::Detailed { recommendations } => {
                let answers = recommendations
                    .iter()
                    .map(|r| {
                        let mark = match r.level.to_ascii_uppercase().as_str() {
                            "N1" => Some(RuggedisingMark::N1),
                            "N2" => Some(RuggedisingMark::N2),
                            "N3" => Some(RuggedisingMark::N3),
                            "N4" => Some(RuggedisingMark::N4),
                            "NA" | "N/A" => None,
                            other => {
                                return Err(format!("ruggedising level '{other}' not in N1..N4/NA"))
                            }
                        };
                        Ok(crate::profile::RuggedisingAnswer {
                            weight: r.weight,
                            mark,
                        })
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                PiRuggedisingSpec::Detailed(answers)
            }
        };

        Ok(MissionProfile {
            name: self.name,
            phases,
            pi_application,
            pi_ruggedising,
            process: ProcessFactors {
                pi_process: self.process.pi_process,
            },
        })
    }
}
