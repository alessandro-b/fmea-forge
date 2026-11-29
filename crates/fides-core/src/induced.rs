//! The induced (overstress) factor Π_induced and its three contributors
//! (FIDES 2009, SPEC-CALC §4).

use model::component::Placement;
use model::profile::{
    CriterionGrade, PiApplicationSpec, PiRuggedisingSpec, PI_APPLICATION_WEIGHTS,
};

use crate::error::EngineError;

/// Π_placement values (FIDES 2009 table).
/// The choice follows the electronic function the item serves, not its
/// technology.
pub fn pi_placement(p: Placement) -> f64 {
    match p {
        Placement::DigitalNonInterface => 1.0,
        Placement::DigitalInterface => 1.6,
        Placement::AnalogueLowLevelNonInterface => 1.3,
        Placement::AnalogueLowLevelInterface => 2.0,
        Placement::AnaloguePowerNonInterface => 1.6,
        Placement::AnaloguePowerInterface => 2.5,
    }
}

/// Grade weighting P_marks: 0 → 1, 1 → 3.2, 2 → 10
/// (FIDES 2009, Π_application Table 2).
fn grade_weight(g: CriterionGrade) -> f64 {
    match g {
        CriterionGrade::Favourable => 1.0,
        CriterionGrade::Moderate => 3.2,
        CriterionGrade::Unfavourable => 10.0,
    }
}

/// Resolve Π_application to one value per phase.
///
/// Detailed method (FIDES 2009):
/// `Π_application = (1/66) · Σ_k P_marks_k · P_OS_k`
/// over the 8 fixed criteria (weights in
/// [`model::profile::PI_APPLICATION_WEIGHTS`], Σ = 66).
pub fn pi_application_per_phase(
    spec: &PiApplicationSpec,
    phase_count: usize,
) -> Result<Vec<f64>, EngineError> {
    match spec {
        PiApplicationSpec::Imposed(values) => {
            if values.len() != phase_count {
                return Err(EngineError::PiApplicationLength {
                    got: values.len(),
                    phases: phase_count,
                });
            }
            for &v in values {
                // Theoretical minimum is 1 (all criteria favourable).
                if !v.is_finite() || v < 1.0 {
                    return Err(EngineError::PiApplicationValue { value: v });
                }
            }
            Ok(values.clone())
        }
        PiApplicationSpec::Detailed(criteria) => {
            if criteria.len() != PI_APPLICATION_WEIGHTS.len() {
                return Err(EngineError::PiApplicationCriteria {
                    got: criteria.len(),
                });
            }
            let total_weight: f64 = PI_APPLICATION_WEIGHTS.iter().map(|&(_, w)| w).sum(); // = 66
            let mut out = Vec::with_capacity(phase_count);
            for phase in 0..phase_count {
                let mut sum = 0.0;
                for (criterion, grades) in criteria.iter().enumerate() {
                    if grades.len() != phase_count {
                        return Err(EngineError::PiApplicationGrades {
                            criterion,
                            got: grades.len(),
                            phases: phase_count,
                        });
                    }
                    // P_marks_k · P_OS_k for this criterion in this phase.
                    sum += grade_weight(grades[phase]) * PI_APPLICATION_WEIGHTS[criterion].1;
                }
                out.push(sum / total_weight);
            }
            Ok(out)
        }
    }
}

/// Resolve Π_ruggedising to a single project value.
///
/// Detailed method (FIDES 2009):
/// `Π_ruggedising = e^(0.7 · (1 − recom_grade))`,
/// `recom_grade = Σ weight_j · mark_j / (3 · Σ weight_applicable)`.
/// The denominator is 225 when all 16 recommendations apply (3 · 75); a
/// recommendation marked not-applicable is removed from both sums exactly as
/// the Guide's note allows. Imposed default is 1.7 when not evaluated.
pub fn pi_ruggedising(spec: &PiRuggedisingSpec) -> Result<f64, EngineError> {
    match spec {
        PiRuggedisingSpec::Imposed(v) => {
            if !v.is_finite() || *v < 1.0 {
                return Err(EngineError::PiRuggedisingValue { value: *v });
            }
            Ok(*v)
        }
        PiRuggedisingSpec::Detailed(answers) => {
            let mut score = 0.0;
            let mut applicable_weight = 0.0;
            for a in answers {
                if !a.weight.is_finite() || a.weight <= 0.0 {
                    return Err(EngineError::PiRuggedisingValue { value: a.weight });
                }
                if let Some(m) = a.mark {
                    score += a.weight * m.mark();
                    applicable_weight += a.weight;
                }
            }
            if applicable_weight == 0.0 {
                return Err(EngineError::PiRuggedisingAllNotApplicable);
            }
            // recom_grade ∈ [0, 1]; denominator = best-case score of the
            // applicable set (225 for the full 16 recommendations, FIDES 2009).
            let recom_grade = score / (3.0 * applicable_weight);
            Ok((0.7 * (1.0 - recom_grade)).exp())
        }
    }
}

/// Π_induced for one phase
/// (FIDES 2009):
///
/// ```text
/// Π_induced,i = (Π_placement · Π_application,i · Π_ruggedising)^(0.511 · ln C_sensitivity)
/// ```
///
/// `C_sensitivity` comes from the family datasheet (SPEC-CALC §4 list); the
/// EOS/MOS/TOS marks are informational only and never enter the calculation
/// (FIDES 2009).
#[inline]
pub fn pi_induced(
    pi_placement: f64,
    pi_application: f64,
    pi_ruggedising: f64,
    c_sensitivity: f64,
) -> f64 {
    (pi_placement * pi_application * pi_ruggedising).powf(0.511 * c_sensitivity.ln())
}
