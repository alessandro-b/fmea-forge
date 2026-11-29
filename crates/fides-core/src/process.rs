//! Process contributing factors: Π_PM and Π_Process (SPEC-CALC §3).

use model::component::{FamilySpec, PartQuality};

use crate::error::EngineError;

/// Guide default Π_PM when the part quality is not evaluated:
/// 1.7 for active components, 1.6 for all other items
/// (FIDES 2009).
pub const PI_PM_DEFAULT_ACTIVE: f64 = 1.7;
pub const PI_PM_DEFAULT_OTHER: f64 = 1.6;

/// Π_PM — part-manufacturing factor
/// (FIDES 2009):
///
/// ```text
/// Π_PM = e^( 1.39 · (1 − Part_Grade) − 0.69 )
/// Part_Grade (active parts) = (QA_manufacturer + QA_component + RA_component) · ε / 36
/// Part_Grade (other items)  = (QA_manufacturer + QA_component) · ε / 24
/// ```
///
/// Grades are 0..=3, ε is 1..=4 (FIDES 2009 tables). Active parts are
/// ICs, ASICs, discretes, LEDs and optocouplers
/// ([`FamilySpec::is_active_part`]). Computed per component; the defaults
/// apply only when quality was not evaluated (SPEC-CALC §9, interpretation 5,
/// validated BOM-wide against the reference results).
pub fn pi_pm(
    reference: &str,
    family: &FamilySpec,
    quality: &PartQuality,
) -> Result<f64, EngineError> {
    let active = family.is_active_part();
    match quality {
        PartQuality::Default => Ok(if active {
            PI_PM_DEFAULT_ACTIVE
        } else {
            PI_PM_DEFAULT_OTHER
        }),
        PartQuality::Evaluated {
            qa_manufacturer,
            qa_component,
            ra_component,
            epsilon,
        } => {
            for g in [qa_manufacturer.0, qa_component.0] {
                if g > 3 {
                    return Err(EngineError::GradeRange {
                        reference: reference.into(),
                        value: g,
                    });
                }
            }
            if !(1..=4).contains(&epsilon.0) {
                return Err(EngineError::EpsilonRange {
                    reference: reference.into(),
                    value: epsilon.0,
                });
            }
            // Part_Grade numerator/denominator per the active/other split.
            let part_grade = if active {
                let ra = ra_component.ok_or_else(|| EngineError::MissingRaComponent {
                    reference: reference.into(),
                })?;
                if ra.0 > 3 {
                    return Err(EngineError::GradeRange {
                        reference: reference.into(),
                        value: ra.0,
                    });
                }
                f64::from(qa_manufacturer.0 + qa_component.0 + ra.0) * f64::from(epsilon.0) / 36.0
            } else {
                f64::from(qa_manufacturer.0 + qa_component.0) * f64::from(epsilon.0) / 24.0
            };
            // Π_PM = e^(1.39·(1 − Part_Grade) − 0.69), range 0.5..=2 (FIDES 2009,
            // range statement FIDES 2009).
            Ok((1.39 * (1.0 - part_grade) - 0.69).exp())
        }
    }
}

/// Π_Process input validation — Phase 1 takes the value directly; the audit
/// that derives it is out of scope (SPEC-CALC §3.2). Guide range 1..=8,
/// default 4.0 when not evaluated (FIDES 2009).
pub fn validate_pi_process(value: f64) -> Result<f64, EngineError> {
    if !value.is_finite() || !(1.0..=8.0).contains(&value) {
        return Err(EngineError::PiProcessRange { value });
    }
    Ok(value)
}

/// Guide default Π_Process_ASIC when not evaluated (FIDES 2009).
pub const PI_PROCESS_ASIC_DEFAULT: f64 = 2.5;

/// Π_Process_ASIC input validation — range 1..=4 (FIDES 2009).
pub fn validate_pi_process_asic(value: Option<f64>) -> Result<f64, EngineError> {
    match value {
        None => Ok(PI_PROCESS_ASIC_DEFAULT),
        Some(v) if v.is_finite() && (1.0..=4.0).contains(&v) => Ok(v),
        Some(v) => Err(EngineError::PiProcessAsicRange { value: v }),
    }
}
