//! FMEDA computation (Phase 4, docs/fmeda-spec.md).
//!
//! Sources, all on file and cited by page: the reference FMEDA workbook
//! (the reference FMEDA workbook, cell formulas), ISO 26262-5:2011 Annex C
//! (Eq. C.5, Eq. C.6; Tables 4/5, Table 6) and
//! ISO 26262-10:2012 §8.3.3 (PMHF formulas).
//!
//! ```text
//! per entry:  du = λ·[DU] + λ(1−O)·[DD]      dd = λ·O·[DD]
//!             su_latent = λ·[SU] + λ(1−O)·[SD]      sd_det = λ·O·[SD]
//! metrics:    spfm           = 1 − Σdu/λ_item                (Eq. C.5)
//!             lfm_iso        = 1 − Σsu_latent/(λ_item − Σdu) (Eq. C.6)
//! lfm_simplified = 1 − Σsu_latent/λ_item (reference workbook)
//!             pmhf [1/h]     = Σdu·1e-9 + Σ 0.5·λm·λsm·T·1e-18  (§8.3.3)
//! ```

use model::fmea::{Asil, DualPointPair, FmedaClass};
use model::units::Fit;

use crate::error::FmeaError;

/// One classified failure-mode entry (λ already includes the mode share).
#[derive(Debug, Clone)]
pub struct FmedaEntry {
    /// Cause/mode identifier for reporting.
    pub label: String,
    pub lambda: Fit,
    pub class: FmedaClass,
    /// Fault coverage O ∈ [0,1]; required for SD/DD, ignored for SU/DU.
    pub coverage: Option<f64>,
}

/// Target values per ASIL — SPFM Table 4, LFM Table 5, PMHF Table 6 of
/// ISO 26262-5:2011 ("possible source for the derivation of the target").
pub fn targets(asil: Asil) -> (f64, f64, f64) {
    match asil {
        Asil::B => (0.90, 0.60, 1e-7),
        Asil::C => (0.97, 0.80, 1e-7),
        Asil::D => (0.99, 0.90, 1e-8),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TargetCheck {
    pub asil: Asil,
    pub spfm_target: f64,
    pub spfm_pass: bool,
    /// LFM compared using the ISO form (Eq. C.6).
    pub lfm_target: f64,
    pub lfm_pass: bool,
    pub pmhf_target_per_hour: f64,
    pub pmhf_pass: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FmedaResult {
    /// Σ λ_total of the in-scope components (the caller defines scope).
    pub lambda_item: Fit,
    /// Σ λ of the classified entries.
    pub classified: Fit,
    /// λ_item − classified (reported, never silently classified).
    pub unclassified: Fit,
    /// Single-point + residual rate (ISO λ_SPF + λ_RF).
    pub du: Fit,
    /// Dangerous detected rate.
    pub dd: Fit,
    /// Latent rate (ISO λ_MPF,latent).
    pub su_latent: Fit,
    /// Safe detected rate (no metric uses it).
    pub sd_detected: Fit,
    /// du + dd (workbook "random hardware fault metric").
    pub rhf: Fit,
    pub spfm: f64,
    pub lfm_iso: f64,
    pub lfm_simplified: f64,
    /// Average probability per hour; first-order + declared dual-points.
    pub pmhf_per_hour: f64,
    /// Number of dual-point pairs included in the PMHF (0 = first-order).
    pub dual_point_pairs: usize,
    pub targets: Option<TargetCheck>,
}

/// Compute the FMEDA over classified entries.
///
/// `lambda_item` is the item failure rate (Σ λ_total of in-scope
/// components); `lifetime_hours` and `dual_points` feed the PMHF
/// second-order term (ignored with a typed error if pairs are given
/// without a lifetime).
pub fn compute_fmeda(
    entries: &[FmedaEntry],
    lambda_item: Fit,
    asil: Option<Asil>,
    lifetime_hours: Option<f64>,
    dual_points: &[DualPointPair],
) -> Result<FmedaResult, FmeaError> {
    if !lambda_item.value().is_finite() || lambda_item.value() <= 0.0 {
        return Err(FmedaError::LambdaItem {
            value: lambda_item.value(),
        }
        .into());
    }
    let mut du = 0.0f64;
    let mut dd = 0.0f64;
    let mut su_latent = 0.0f64;
    let mut sd_detected = 0.0f64;
    let mut classified = 0.0f64;

    for e in entries {
        let lambda = e.lambda.value();
        if !lambda.is_finite() || lambda < 0.0 {
            return Err(FmedaError::EntryLambda {
                label: e.label.clone(),
                value: lambda,
            }
            .into());
        }
        classified += lambda;
        match e.class {
            FmedaClass::DangerousUndetected => du += lambda,
            FmedaClass::SafeUndetected => su_latent += lambda,
            FmedaClass::DangerousDetected | FmedaClass::SafeDetected => {
                let coverage = e.coverage.ok_or_else(|| FmedaError::MissingCoverage {
                    label: e.label.clone(),
                })?;
                if !(0.0..=1.0).contains(&coverage) {
                    return Err(FmedaError::CoverageRange {
                        label: e.label.clone(),
                        value: coverage,
                    }
                    .into());
                }
                if e.class == FmedaClass::DangerousDetected {
                    dd += lambda * coverage;
                    du += lambda * (1.0 - coverage);
                } else {
                    sd_detected += lambda * coverage;
                    su_latent += lambda * (1.0 - coverage);
                }
            }
        }
    }

    let unclassified = lambda_item.value() - classified;
    // Classified rates exceeding the item rate mean the scope is wrong
    // (double-counted shares); small negative slack only from rounding.
    if unclassified < -1e-9 * lambda_item.value() {
        return Err(FmedaError::ScopeExceeded {
            classified,
            lambda_item: lambda_item.value(),
        }
        .into());
    }

    let spfm = 1.0 - du / lambda_item.value();
    let lfm_denominator = lambda_item.value() - du;
    if !lfm_denominator.is_finite() || lfm_denominator <= 0.0 {
        return Err(FmedaError::LfmDenominator {
            value: lfm_denominator,
        }
        .into());
    }
    let lfm_iso = 1.0 - su_latent / lfm_denominator;
    let lfm_simplified = 1.0 - su_latent / lambda_item.value();

    // PMHF (ISO 26262-10 §8.3.3): first-order term + simplified dual-point
    // term 0.5·λ_m,DPF·λ_sm,DPF,latent·T (FIT² × hours → 1e-18 scale).
    let mut pmhf = du * 1e-9;
    if !dual_points.is_empty() {
        let lifetime = lifetime_hours.ok_or(FmedaError::MissingLifetime)?;
        if !lifetime.is_finite() || lifetime <= 0.0 {
            return Err(FmedaError::Lifetime { value: lifetime }.into());
        }
        for pair in dual_points {
            if pair.mission_dpf_fit < 0.0 || pair.sm_dpf_latent_fit < 0.0 {
                return Err(FmedaError::DualPoint {
                    name: pair.name.clone(),
                }
                .into());
            }
            pmhf += 0.5 * pair.mission_dpf_fit * pair.sm_dpf_latent_fit * lifetime * 1e-18;
        }
    }

    let targets_check = asil.map(|a| {
        let (spfm_target, lfm_target, pmhf_target) = targets(a);
        TargetCheck {
            asil: a,
            spfm_target,
            spfm_pass: spfm >= spfm_target,
            lfm_target,
            lfm_pass: lfm_iso >= lfm_target,
            pmhf_target_per_hour: pmhf_target,
            pmhf_pass: pmhf < pmhf_target,
        }
    });

    Ok(FmedaResult {
        lambda_item,
        classified: Fit(classified),
        unclassified: Fit(unclassified.max(0.0)),
        du: Fit(du),
        dd: Fit(dd),
        su_latent: Fit(su_latent),
        sd_detected: Fit(sd_detected),
        rhf: Fit(du + dd),
        spfm,
        lfm_iso,
        lfm_simplified,
        pmhf_per_hour: pmhf,
        dual_point_pairs: dual_points.len(),
        targets: targets_check,
    })
}

/// FMEDA-specific typed errors (wrapped into [`FmeaError`]).
#[derive(Debug, thiserror::Error, PartialEq)]
pub enum FmedaError {
    #[error("FMEDA: item failure rate {value} must be > 0")]
    LambdaItem { value: f64 },
    #[error("FMEDA entry '{label}': lambda {value} must be finite and >= 0")]
    EntryLambda { label: String, value: f64 },
    #[error("FMEDA entry '{label}': SD/DD classification requires a coverage value")]
    MissingCoverage { label: String },
    #[error("FMEDA entry '{label}': coverage {value} outside [0, 1]")]
    CoverageRange { label: String, value: f64 },
    #[error("FMEDA: classified rate {classified} FIT exceeds the item rate {lambda_item} FIT — check shares/scope")]
    ScopeExceeded { classified: f64, lambda_item: f64 },
    #[error("FMEDA: LFM denominator (lambda_item - du) = {value} must be > 0")]
    LfmDenominator { value: f64 },
    #[error("FMEDA: dual_points given but lifetime_hours is missing")]
    MissingLifetime,
    #[error("FMEDA: lifetime_hours {value} must be > 0")]
    Lifetime { value: f64 },
    #[error("FMEDA dual-point pair '{name}': rates must be >= 0")]
    DualPoint { name: String },
}
