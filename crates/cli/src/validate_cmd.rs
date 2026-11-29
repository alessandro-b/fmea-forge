//! `fmea-forge validate` — dry-run diagnostics for project inputs.
//!
//! Unlike `predict`/`compute` (which stop at the first typed error, as a
//! calculation must), validation collects EVERY problem it can find so a
//! real BOM/FMEA can be fixed in one pass: profile domain errors, per-row
//! BOM parse errors, per-component engine errors, FMEA structural errors
//! and FMEDA classification errors. Nothing is persisted.

use std::path::Path;

use fides_core::{Fides2009, PredictionEngine};
use model::fmea::FmeaDefinition;
use model::wire::ProfileFile;

use crate::bom;

pub struct ValidationReport {
    pub errors: Vec<String>,
    pub summary: String,
}

pub fn validate(
    bom_path: &Path,
    profile_path: &Path,
    fmea_path: Option<&Path>,
) -> Result<ValidationReport, String> {
    let mut errors: Vec<String> = Vec::new();

    // ---- profile: parse + engine domain validation ----------------------
    let profile_text = std::fs::read_to_string(profile_path)
        .map_err(|e| format!("cannot read profile '{}': {e}", profile_path.display()))?;
    let profile = match serde_yaml::from_str::<ProfileFile>(&profile_text)
        .map_err(|e| e.to_string())
        .and_then(|f| f.into_mission_profile())
    {
        Ok(p) => p,
        Err(e) => {
            // Without a valid profile nothing else can be checked.
            return Ok(ValidationReport {
                errors: vec![format!("profile: {e}")],
                summary: "profile invalid — fix it first, then re-run\n".into(),
            });
        }
    };
    let engine = Fides2009;
    // Engine-level domain validation of the profile (T, ΔT, RH, Grms,
    // hours sum, Π specs) surfaces through a probe prediction on the first
    // component; but do it explicitly via a cheap context build by
    // predicting each component below — a profile domain error will repeat
    // identically on every component, so report it once.
    let mut profile_error_reported = false;

    // ---- BOM: every row, then every component through the engine --------
    let (components, row_errors) = bom::validate_rows(bom_path, &profile)?;
    for e in row_errors {
        errors.push(format!("bom {e}"));
    }
    let mut lambda_totals = std::collections::BTreeMap::new();
    for component in &components {
        match engine.predict(&profile, component) {
            Ok(p) => {
                lambda_totals.insert(component.reference.clone(), p.lambda_total);
            }
            Err(e) => {
                let message = e.to_string();
                let is_profile_error = matches!(
                    e,
                    fides_core::error::EngineError::EmptyProfile
                        | fides_core::error::EngineError::PhaseHoursSum { .. }
                        | fides_core::error::EngineError::BadPhaseValue { .. }
                        | fides_core::error::EngineError::OutOfDomain { .. }
                );
                if is_profile_error {
                    if !profile_error_reported {
                        errors.push(format!("profile: {message}"));
                        profile_error_reported = true;
                    }
                } else {
                    errors.push(format!("component '{}': {message}", component.reference));
                }
            }
        }
    }

    // ---- FMEA: parse + structural + FMEDA -------------------------------
    let mut fmea_stats = String::new();
    if let Some(path) = fmea_path {
        let text = std::fs::read_to_string(path)
            .map_err(|e| format!("cannot read fmea '{}': {e}", path.display()))?;
        match serde_yaml::from_str::<FmeaDefinition>(&text) {
            Err(e) => errors.push(format!("fmea: {e}")),
            Ok(definition) => {
                if let Err(e) = fmea_core::compute_fmea(&definition, &lambda_totals) {
                    errors.push(format!("fmea: {e}"));
                }
                let classified = definition
                    .causes
                    .iter()
                    .filter(|c| c.fmeda.is_some())
                    .count();
                fmea_stats = format!(
                    ", fmea: {} causes ({} FMEDA-classified)",
                    definition.causes.len(),
                    classified
                );
            }
        }
    }

    let summary = if errors.is_empty() {
        format!("OK — {} components valid{}\n", components.len(), fmea_stats)
    } else {
        let mut s = format!("{} problem(s) found:\n", errors.len());
        for e in &errors {
            s.push_str(&format!("  - {e}\n"));
        }
        s
    };
    Ok(ValidationReport { errors, summary })
}
