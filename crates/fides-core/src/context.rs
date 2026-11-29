//! Validated per-phase computation context.
//!
//! Building a [`ProfileContext`] performs every profile-level validation
//! (SPEC-CALC §2 domains, 8760-hour sum, Π specifications) and precomputes
//! the phase quantities every family model consumes: the annual weight, the
//! two thermal-cycling terms, the Peck terms for both exponent coefficients,
//! the Basquin term, the resolved Π_application and the chemical pollution
//! product. Families then only apply their own λ₀/γ/Ea data.

use model::profile::{
    ApplicationPollution, EnvironmentalPollution, MissionProfile, Phase, ProtectionLevel,
    SalinePollution, HOURS_PER_YEAR,
};
use model::units::Celsius;

use crate::error::{DomainQuantity, EngineError};
use crate::induced::{pi_application_per_phase, pi_induced, pi_ruggedising};
use crate::process::validate_pi_process;
use crate::stress;

/// Validity bounds (SPEC-CALC §2, FIDES 2009).
const T_AMBIENT_MIN: f64 = -55.0; // FIDES 2009 domain
const T_AMBIENT_MAX: f64 = 125.0; // FIDES 2009 domain
const DT_CYCLING_MAX: f64 = 180.0; // FIDES 2009 domain
const T_MAX_CYCLING_MAX: f64 = 125.0; // FIDES 2009 domain
const RH_MIN: f64 = 0.0; // FIDES 2009 domain
const RH_MAX: f64 = 100.0; // FIDES 2009 domain
/// 40 × G_RMS0 = 20 Grms — Guide typo resolved in docs/discrepancies/002.
const G_RMS_MAX: f64 = 20.0; // FIDES 2009 domain
/// Tolerance on the one-year sum (FIDES 2009); profiles are hand-built, so half
/// an hour of rounding slack is accepted and documented.
const HOURS_SUM_TOLERANCE: f64 = 0.5;

/// Precomputed per-phase quantities.
#[derive(Debug, Clone)]
pub struct PhaseContext {
    /// t_annual / 8760 — the phase weight of the general model
    /// (FIDES 2009).
    pub weight: f64,
    pub operating: bool,
    pub ambient: Celsius,
    /// Π_TCy solder-joint form (γ-less), FIDES 2009.
    pub tcy_solder: f64,
    /// Π_TCy case form (γ-less), FIDES 2009.
    pub tcy_case: f64,
    /// Peck term with k = 0.9 (components), FIDES 2009.
    pub rh_components: f64,
    /// Peck term with k = 0.8 (PCB & connectors), FIDES 2009.
    pub rh_board: f64,
    /// Basquin term (γ-less), FIDES 2009.
    pub mech: f64,
    /// Resolved Π_application for this phase.
    pub pi_application: f64,
    /// Π_sal · Π_envir · Π_zone · Π_prot — the chemical pollution product of
    /// the PCB/connector/fuse/relay/switch sheets (FIDES 2009 values).
    pub chem_product: f64,
}

/// Validated profile-level context.
#[derive(Debug, Clone)]
pub struct ProfileContext {
    pub phases: Vec<PhaseContext>,
    pub pi_ruggedising: f64,
    pub pi_process: f64,
}

/// Π_sal: low 1 / high 2 (FIDES 2009).
fn pi_sal(p: SalinePollution) -> f64 {
    match p {
        SalinePollution::Low => 1.0,
        SalinePollution::High => 2.0,
    }
}

/// Π_envir: low 1 / moderate 1.5 / high 2 (FIDES 2009).
fn pi_envir(p: EnvironmentalPollution) -> f64 {
    match p {
        EnvironmentalPollution::Low => 1.0,
        EnvironmentalPollution::Moderate => 1.5,
        EnvironmentalPollution::High => 2.0,
    }
}

/// Π_zone: low 1 / moderate 2 / high 4 (FIDES 2009; printed "Π_Area" on
/// the fuse/relay sheets — same factor, SPEC-CALC §6.7 note).
fn pi_zone(p: ApplicationPollution) -> f64 {
    match p {
        ApplicationPollution::Low => 1.0,
        ApplicationPollution::Moderate => 2.0,
        ApplicationPollution::High => 4.0,
    }
}

/// Π_prot: hermetic 0 / non-hermetic 1 (FIDES 2009).
fn pi_prot(p: ProtectionLevel) -> f64 {
    match p {
        ProtectionLevel::Hermetic => 0.0,
        ProtectionLevel::NonHermetic => 1.0,
    }
}

fn check_domain(
    phase: &Phase,
    quantity: DomainQuantity,
    value: f64,
    min: f64,
    max: f64,
) -> Result<(), EngineError> {
    if !value.is_finite() || value < min || value > max {
        return Err(EngineError::OutOfDomain {
            phase: phase.name.clone(),
            quantity,
            value,
            min,
            max,
        });
    }
    Ok(())
}

impl ProfileContext {
    /// Validate a mission profile and precompute all phase quantities.
    pub fn build(profile: &MissionProfile) -> Result<ProfileContext, EngineError> {
        if profile.phases.is_empty() {
            return Err(EngineError::EmptyProfile);
        }

        // One-year total (FIDES 2009).
        let sum: f64 = profile.phases.iter().map(|p| p.calendar_time.value()).sum();
        if !sum.is_finite() || (sum - HOURS_PER_YEAR).abs() > HOURS_SUM_TOLERANCE {
            return Err(EngineError::PhaseHoursSum { sum });
        }

        let pi_app = pi_application_per_phase(&profile.pi_application, profile.phases.len())?;
        let pi_rugg = pi_ruggedising(&profile.pi_ruggedising)?;
        let pi_process = validate_pi_process(profile.process.pi_process)?;

        let mut phases = Vec::with_capacity(profile.phases.len());
        for (phase, &pi_application) in profile.phases.iter().zip(pi_app.iter()) {
            // Positivity / finiteness of the raw phase inputs.
            let t = phase.calendar_time.value();
            if !t.is_finite() || t <= 0.0 {
                return Err(EngineError::BadPhaseValue {
                    phase: phase.name.clone(),
                    what: "calendar_time",
                    value: t,
                });
            }
            let theta = phase.cycling.cycle_duration.value();
            if !theta.is_finite() || theta <= 0.0 {
                return Err(EngineError::BadPhaseValue {
                    phase: phase.name.clone(),
                    what: "cycle_duration",
                    value: theta,
                });
            }
            let ncy = phase.cycling.cycles_per_year;
            if !ncy.is_finite() || ncy < 0.0 {
                return Err(EngineError::BadPhaseValue {
                    phase: phase.name.clone(),
                    what: "cycles_per_year",
                    value: ncy,
                });
            }

            // Guide validity domains (typed errors, brief §4.2).
            check_domain(
                phase,
                DomainQuantity::AmbientTemperature,
                phase.ambient_temperature.value(),
                T_AMBIENT_MIN,
                T_AMBIENT_MAX,
            )?;
            check_domain(
                phase,
                DomainQuantity::CyclingAmplitude,
                phase.cycling.delta_t.value(),
                0.0,
                DT_CYCLING_MAX,
            )?;
            check_domain(
                phase,
                DomainQuantity::CyclingMaxTemperature,
                phase.cycling.t_max.value(),
                T_AMBIENT_MIN,
                T_MAX_CYCLING_MAX,
            )?;
            check_domain(
                phase,
                DomainQuantity::RelativeHumidity,
                phase.relative_humidity.value(),
                RH_MIN,
                RH_MAX,
            )?;
            check_domain(
                phase,
                DomainQuantity::Vibration,
                phase.vibration.value(),
                0.0,
                G_RMS_MAX,
            )?;

            phases.push(PhaseContext {
                weight: t / HOURS_PER_YEAR,
                operating: phase.operating,
                ambient: phase.ambient_temperature,
                tcy_solder: stress::tcy_solder(
                    ncy,
                    phase.calendar_time,
                    phase.cycling.cycle_duration,
                    phase.cycling.delta_t,
                    phase.cycling.t_max,
                ),
                tcy_case: stress::tcy_case(
                    ncy,
                    phase.calendar_time,
                    phase.cycling.delta_t,
                    phase.cycling.t_max,
                ),
                rh_components: stress::rh_peck(
                    phase.relative_humidity,
                    phase.ambient_temperature,
                    0.9,
                ),
                rh_board: stress::rh_peck(phase.relative_humidity, phase.ambient_temperature, 0.8),
                mech: stress::mech(phase.vibration),
                pi_application,
                chem_product: pi_sal(phase.saline)
                    * pi_envir(phase.environmental)
                    * pi_zone(phase.application_pollution)
                    * pi_prot(phase.protection),
            });
        }

        Ok(ProfileContext {
            phases,
            pi_ruggedising: pi_rugg,
            pi_process,
        })
    }

    /// Π_induced for phase `i` given the component's placement value and the
    /// family C_sensitivity (SPEC-CALC §4).
    #[inline]
    pub fn pi_induced(&self, i: usize, pi_placement: f64, c_sensitivity: f64) -> f64 {
        pi_induced(
            pi_placement,
            self.phases[i].pi_application,
            self.pi_ruggedising,
            c_sensitivity,
        )
    }
}
