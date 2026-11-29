//! Report structure and the three output formats (brief §5 DoD:
//! table | json | csv, engine + guide edition stamped in every output).

use fides_core::{SystemPrediction, ENGINE_NAME, ENGINE_VERSION, GUIDE_EDITION};
use model::profile::MissionProfile;
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct Report {
    pub meta: Meta,
    pub components: Vec<ComponentReport>,
    pub lambda_system_fit: f64,
}

#[derive(Debug, Serialize)]
pub struct Meta {
    pub engine: String,
    pub engine_version: String,
    pub methodology: String,
    pub profile_name: String,
    pub phase_count: usize,
    /// Gate + golden-suite status (brief §0 schema): the Phase-1 engine is
    /// validated against 33 approved golden cases (private validation suite).
    pub validation_status: String,
}

#[derive(Debug, Serialize)]
pub struct ComponentReport {
    pub reference: String,
    pub quantity: u32,
    pub lambda_unit_fit: f64,
    pub lambda_total_fit: f64,
    pub thermal: f64,
    pub thermal_cycling: f64,
    pub mechanical: f64,
    pub humidity: f64,
    pub thermo_electrical: f64,
    pub chemical: f64,
    pub electrical: f64,
    pub limited_life: bool,
}

impl Report {
    pub fn build(profile: &MissionProfile, system: SystemPrediction) -> Report {
        let components = system
            .components
            .iter()
            .map(|(reference, p)| ComponentReport {
                reference: reference.clone(),
                quantity: (p.lambda_total.value() / p.lambda_unit.value().max(f64::MIN_POSITIVE))
                    .round() as u32,
                lambda_unit_fit: p.lambda_unit.value(),
                lambda_total_fit: p.lambda_total.value(),
                thermal: p.breakdown.thermal.value(),
                thermal_cycling: p.breakdown.thermal_cycling.value(),
                mechanical: p.breakdown.mechanical.value(),
                humidity: p.breakdown.humidity.value(),
                thermo_electrical: p.breakdown.thermo_electrical.value(),
                chemical: p.breakdown.chemical.value(),
                electrical: p.breakdown.electrical.value(),
                limited_life: p.limited_life,
            })
            .collect();
        Report {
            meta: Meta {
                engine: ENGINE_NAME.into(),
                engine_version: ENGINE_VERSION.into(),
                methodology: GUIDE_EDITION.into(),
                profile_name: profile.name.clone(),
                phase_count: profile.phases.len(),
                validation_status: "Validated (33 golden cases, private validation suite)".into(),
            },
            components,
            lambda_system_fit: system.lambda_system.value(),
        }
    }

    pub fn to_json(&self) -> String {
        // Serializing a plain data struct of finite floats cannot fail; if
        // it ever did (e.g. a future non-finite field), degrade loudly
        // rather than panic (no unwrap/expect outside tests, brief §5).
        serde_json::to_string_pretty(self)
            .unwrap_or_else(|e| format!("{{\"error\":\"report serialization failed: {e}\"}}"))
    }

    pub fn to_csv(&self) -> String {
        let mut out = String::new();
        // Metadata as leading comment lines so the numeric block stays clean.
        out.push_str(&format!(
            "# {} {} — {} — profile '{}' — {}\n",
            self.meta.engine,
            self.meta.engine_version,
            self.meta.methodology,
            self.meta.profile_name,
            self.meta.validation_status,
        ));
        out.push_str(
            "reference,quantity,lambda_unit_fit,lambda_total_fit,thermal,thermal_cycling,\
             mechanical,humidity,thermo_electrical,chemical,electrical,limited_life\n",
        );
        for c in &self.components {
            out.push_str(&format!(
                "{},{},{},{},{},{},{},{},{},{},{},{}\n",
                c.reference,
                c.quantity,
                c.lambda_unit_fit,
                c.lambda_total_fit,
                c.thermal,
                c.thermal_cycling,
                c.mechanical,
                c.humidity,
                c.thermo_electrical,
                c.chemical,
                c.electrical,
                c.limited_life,
            ));
        }
        out.push_str(&format!("# lambda_system_fit,{}\n", self.lambda_system_fit));
        out
    }

    pub fn to_table(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!(
            "{} {} — {}\nprofile: {} ({} phases) — {}\n\n",
            self.meta.engine,
            self.meta.engine_version,
            self.meta.methodology,
            self.meta.profile_name,
            self.meta.phase_count,
            self.meta.validation_status,
        ));
        out.push_str(&format!(
            "{:<10} {:>4} {:>12} {:>12} {:>10} {:>10} {:>10} {:>10} {:>10} {:>10} {:>10}  {}\n",
            "ref",
            "qty",
            "λ unit",
            "λ total",
            "thermal",
            "TCy",
            "mech",
            "humidity",
            "th-el",
            "chemical",
            "electrical",
            "note"
        ));
        for c in &self.components {
            out.push_str(&format!(
                "{:<10} {:>4} {:>12.5} {:>12.5} {:>10.4} {:>10.4} {:>10.4} {:>10.4} {:>10.4} {:>10.4} {:>10.4}  {}\n",
                c.reference,
                c.quantity,
                c.lambda_unit_fit,
                c.lambda_total_fit,
                c.thermal,
                c.thermal_cycling,
                c.mechanical,
                c.humidity,
                c.thermo_electrical,
                c.chemical,
                c.electrical,
                if c.limited_life { "limited-life" } else { "" },
            ));
        }
        let mtbf = if self.lambda_system_fit > 0.0 {
            // MTBF = 1e9/λ[FIT] hours: the reciprocal of the failure rate —
            // a unit change, not a wear-out life claim.
            format!(" (MTBF = {:.0} h)", 1e9 / self.lambda_system_fit)
        } else {
            String::new()
        };
        out.push_str(&format!(
            "\nλ system = {:.6} FIT{mtbf}\n",
            self.lambda_system_fit
        ));
        out
    }
}
