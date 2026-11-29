//! λ → Occurrence derivation and FMEA computation.
//!
//! The chain (documented in `docs/lambda-to-occurrence.md`, echoed in every
//! export):
//!
//! ```text
//! λ_cause  = Σ_links  λ_total(component) · share            [FIT]
//! P_life   = 1 − e^(−λ_cause · 10⁻⁹ · service_life_hours)   [probability]
//! ppm      = P_life · 10⁶                                    [ppm over life]
//! O        = mapping(ppm)      — highest class whose threshold ppm reaches
//! RPN      = S · O · D         per cause (S from the mode, D from the cause)
//! ```
//!
//! The exponential form is the constant-rate reliability function
//! (R = e^(−λt)); for the small λt of electronics it is ≈ λt but stays
//! correct for long lives and high rates. The mapping thresholds are
//! PROJECT CONFIGURATION with a mandatory `source` note — this tool never
//! hardcodes a copyrighted handbook table.

use std::collections::{BTreeMap, BTreeSet};

use model::fmea::{FmeaDefinition, OccurrenceMapping};
use model::units::Fit;

use crate::error::FmeaError;

/// Computed values for one cause.
#[derive(Debug, Clone, PartialEq)]
pub struct CauseResult {
    pub cause_id: String,
    pub lambda: Fit,
    pub probability_ppm: f64,
    pub occurrence: u8,
    pub rpn: u32,
}

/// Computed values for one failure mode (aggregated over its causes).
#[derive(Debug, Clone, PartialEq)]
pub struct ModeResult {
    pub mode_id: String,
    /// Σ λ of the causes (a mode occurs when any cause occurs).
    pub lambda: Fit,
    /// Occurrence of the mode: derived from the mode's total λ (documented
    /// choice — a mode fires when any of its causes does, so its rate is
    /// the sum, not the max).
    pub occurrence: u8,
    /// Highest cause RPN under this mode (the actionable worst case).
    pub max_rpn: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FmeaResults {
    /// Cause results in definition order (deterministic).
    pub causes: Vec<CauseResult>,
    pub modes: Vec<ModeResult>,
}

/// Validate the mapping: classes 2..=10 exactly once, descending, with
/// strictly decreasing ppm thresholds. Class 1 is the implicit floor.
pub fn validate_mapping(m: &OccurrenceMapping) -> Result<(), FmeaError> {
    if !m.service_life_hours.is_finite() || m.service_life_hours <= 0.0 {
        return Err(FmeaError::ServiceLife {
            value: m.service_life_hours,
        });
    }
    if m.thresholds.len() != 9 {
        return Err(FmeaError::Thresholds {
            index: m.thresholds.len(),
        });
    }
    let mut expected_class = 10u8;
    let mut last_ppm = f64::INFINITY;
    for (i, &(class, ppm)) in m.thresholds.iter().enumerate() {
        if class != expected_class || !ppm.is_finite() || ppm <= 0.0 || ppm >= last_ppm {
            return Err(FmeaError::Thresholds { index: i });
        }
        expected_class -= 1;
        last_ppm = ppm;
    }
    Ok(())
}

/// Probability of failure over the service life, in ppm:
/// `ppm = (1 − e^(−λ·10⁻⁹·T)) · 10⁶` with λ in FIT and T in hours.
#[inline]
pub fn probability_ppm(lambda: Fit, service_life_hours: f64) -> f64 {
    (1.0 - (-(lambda.value() * 1e-9) * service_life_hours).exp()) * 1e6
}

/// Map a ppm-over-life value onto the Occurrence class: the highest class
/// whose threshold is reached; class 1 below every threshold.
#[inline]
pub fn occurrence_class(m: &OccurrenceMapping, ppm: f64) -> u8 {
    for &(class, min_ppm) in &m.thresholds {
        if ppm >= min_ppm {
            return class;
        }
    }
    1
}

fn check_rating(what: &'static str, id: &str, value: u8) -> Result<(), FmeaError> {
    if !(1..=10).contains(&value) {
        return Err(FmeaError::RatingRange {
            what,
            id: id.to_string(),
            value,
        });
    }
    Ok(())
}

/// Structural validation + full computation of an FMEA against the computed
/// component failure rates (`lambda_total` per BOM reference, from
/// fides-core).
pub fn compute_fmea(
    definition: &FmeaDefinition,
    component_lambda_total: &BTreeMap<String, Fit>,
) -> Result<FmeaResults, FmeaError> {
    if definition.schema != "fmea/v1" {
        return Err(FmeaError::Schema {
            got: definition.schema.clone(),
        });
    }
    validate_mapping(&definition.occurrence_mapping)?;

    // ---- structural checks: unique ids, no dangling references ----------
    let mut block_ids = BTreeSet::new();
    for b in &definition.blocks {
        if !block_ids.insert(b.id.as_str()) {
            return Err(FmeaError::DuplicateId {
                what: "blocks",
                id: b.id.clone(),
            });
        }
    }
    let mut function_ids = BTreeSet::new();
    for f in &definition.functions {
        if !function_ids.insert(f.id.as_str()) {
            return Err(FmeaError::DuplicateId {
                what: "functions",
                id: f.id.clone(),
            });
        }
        if !block_ids.contains(f.block_id.as_str()) {
            return Err(FmeaError::DanglingReference {
                what: "function",
                id: f.id.clone(),
                target: "block",
                reference: f.block_id.clone(),
            });
        }
    }
    let mut mode_severity: BTreeMap<&str, u8> = BTreeMap::new();
    for mode in &definition.failure_modes {
        if mode_severity
            .insert(mode.id.as_str(), mode.severity.0)
            .is_some()
        {
            return Err(FmeaError::DuplicateId {
                what: "failure modes",
                id: mode.id.clone(),
            });
        }
        if !function_ids.contains(mode.function_id.as_str()) {
            return Err(FmeaError::DanglingReference {
                what: "failure mode",
                id: mode.id.clone(),
                target: "function",
                reference: mode.function_id.clone(),
            });
        }
        check_rating("severity of mode", &mode.id, mode.severity.0)?;
    }

    // ---- per-cause computation (definition order, deterministic) --------
    let mapping = &definition.occurrence_mapping;
    let mut cause_ids = BTreeSet::new();
    let mut causes = Vec::with_capacity(definition.causes.len());
    // Mode aggregation accumulators keyed by mode id.
    let mut mode_lambda: BTreeMap<&str, f64> = BTreeMap::new();
    let mut mode_max_rpn: BTreeMap<&str, u32> = BTreeMap::new();

    for cause in &definition.causes {
        if !cause_ids.insert(cause.id.as_str()) {
            return Err(FmeaError::DuplicateId {
                what: "causes",
                id: cause.id.clone(),
            });
        }
        let severity = *mode_severity.get(cause.mode_id.as_str()).ok_or_else(|| {
            FmeaError::DanglingReference {
                what: "cause",
                id: cause.id.clone(),
                target: "failure mode",
                reference: cause.mode_id.clone(),
            }
        })?;
        check_rating("detection of cause", &cause.id, cause.detection.0)?;
        if cause.components.is_empty() {
            return Err(FmeaError::NoComponents {
                id: cause.id.clone(),
            });
        }

        // λ_cause = Σ λ_total(component) · share (left-to-right, bit-stable).
        let mut lambda = 0.0f64;
        for link in &cause.components {
            if !link.share.is_finite() || link.share <= 0.0 || link.share > 1.0 {
                return Err(FmeaError::ShareRange {
                    id: cause.id.clone(),
                    share: link.share,
                });
            }
            let component = component_lambda_total.get(&link.reference).ok_or_else(|| {
                FmeaError::DanglingReference {
                    what: "cause",
                    id: cause.id.clone(),
                    target: "BOM component",
                    reference: link.reference.clone(),
                }
            })?;
            lambda += component.value() * link.share;
        }

        let ppm = probability_ppm(Fit(lambda), mapping.service_life_hours);
        let occurrence = occurrence_class(mapping, ppm);
        // RPN = S × O × D (classic DFMEA product; max 1000).
        let rpn = u32::from(severity) * u32::from(occurrence) * u32::from(cause.detection.0);

        *mode_lambda.entry(cause.mode_id.as_str()).or_insert(0.0) += lambda;
        let entry = mode_max_rpn.entry(cause.mode_id.as_str()).or_insert(0);
        *entry = (*entry).max(rpn);

        causes.push(CauseResult {
            cause_id: cause.id.clone(),
            lambda: Fit(lambda),
            probability_ppm: ppm,
            occurrence,
            rpn,
        });
    }

    // ---- per-mode aggregation (definition order) ------------------------
    let modes = definition
        .failure_modes
        .iter()
        .map(|mode| {
            let lambda = mode_lambda.get(mode.id.as_str()).copied().unwrap_or(0.0);
            let ppm = probability_ppm(Fit(lambda), mapping.service_life_hours);
            ModeResult {
                mode_id: mode.id.clone(),
                lambda: Fit(lambda),
                occurrence: if lambda > 0.0 {
                    occurrence_class(mapping, ppm)
                } else {
                    1
                },
                max_rpn: mode_max_rpn.get(mode.id.as_str()).copied().unwrap_or(0),
            }
        })
        .collect();

    Ok(FmeaResults { causes, modes })
}
