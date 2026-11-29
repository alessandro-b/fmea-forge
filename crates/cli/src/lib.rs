//! fmea-forge CLI library: BOM CSV parsing, report formatting, and the
//! `predict` pipeline. The binary in `main.rs` is a thin clap wrapper so the
//! whole pipeline is testable (snapshot suite, brief §4.4).

pub mod ai_cmd;
pub mod bom;
pub mod fmea_cmd;
pub mod report;
pub mod ui;
pub mod validate_cmd;
pub mod xlsx;

use std::path::Path;

use fides_core::{Fides2009, PredictionEngine};
use model::wire::ProfileFile;

/// Run a prediction: BOM CSV + profile YAML → report structure.
pub fn predict(bom_path: &Path, profile_path: &Path) -> Result<report::Report, String> {
    let profile_text = std::fs::read_to_string(profile_path)
        .map_err(|e| format!("cannot read profile '{}': {e}", profile_path.display()))?;
    let profile_file: ProfileFile = serde_yaml::from_str(&profile_text)
        .map_err(|e| format!("profile '{}': {e}", profile_path.display()))?;
    let profile = profile_file.into_mission_profile()?;

    let components = bom::read_bom(bom_path, &profile)?;

    let engine = Fides2009;
    let system = engine
        .predict_system(&profile, &components)
        .map_err(|e| format!("engine error: {e}"))?;

    Ok(report::Report::build(&profile, system))
}
