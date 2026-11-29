//! Per-stress decomposition of a computed failure rate (brief §2.2:
//! every computed λ must be decomposable per physical contribution).
//!
//! Bucket names follow the reference implementation "BY STRESS" convention the golden files
//! use: thermal cycling sums the case and solder-joint terms; families with
//! a conjoint thermo-electrical factor report it under `thermo_electrical`
//! (FIDES 2009).

use model::units::Fit;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct StressBreakdown {
    pub thermal: Fit,
    pub thermal_cycling: Fit,
    pub mechanical: Fit,
    pub humidity: Fit,
    pub thermo_electrical: Fit,
    pub chemical: Fit,
    pub electrical: Fit,
}

impl StressBreakdown {
    /// Sum of all buckets — the component λ before quantity scaling.
    /// Fixed left-to-right order for bit-stable results (SPEC-CALC §7).
    pub fn total(&self) -> Fit {
        Fit(self.thermal.0
            + self.thermal_cycling.0
            + self.mechanical.0
            + self.humidity.0
            + self.thermo_electrical.0
            + self.chemical.0
            + self.electrical.0)
    }

    /// Multiply every bucket by a common factor (used for Π_PM · Π_Process,
    /// which the general model applies to the whole physical term —
    /// FIDES 2009).
    pub fn scale(&self, k: f64) -> StressBreakdown {
        StressBreakdown {
            thermal: self.thermal.scale(k),
            thermal_cycling: self.thermal_cycling.scale(k),
            mechanical: self.mechanical.scale(k),
            humidity: self.humidity.scale(k),
            thermo_electrical: self.thermo_electrical.scale(k),
            chemical: self.chemical.scale(k),
            electrical: self.electrical.scale(k),
        }
    }

    /// Bucket-wise accumulation (per-phase terms into the component total).
    pub fn accumulate(&mut self, other: &StressBreakdown) {
        self.thermal += other.thermal;
        self.thermal_cycling += other.thermal_cycling;
        self.mechanical += other.mechanical;
        self.humidity += other.humidity;
        self.thermo_electrical += other.thermo_electrical;
        self.chemical += other.chemical;
        self.electrical += other.electrical;
    }
}
