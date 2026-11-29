//! Magnetic-component basic failure rates (FIDES 2009,
//! FIDES 2009, VERIFIED; matched against the reference dataset and goldens FL1/L1).

use model::units::DeltaT;

/// Activation energy for the magnetic thermo-electrical factor (FIDES 2009).
pub const MAGNETIC_EA: f64 = 0.15;

pub struct MagneticRow {
    pub code: &'static str,
    pub name: &'static str,
    pub lambda0: f64,
    pub g_thel: f64,
    pub g_tcy: f64,
    pub g_mech: f64,
    /// Typical ΔT (°C) used only when the BOM does not provide a better
    /// estimate (FIDES 2009; SPEC-CALC §9, interpretation 4: BOM value wins).
    pub typical_rise: DeltaT,
    pub c_sensitivity: f64,
}

pub const MAGNETICS: &[MagneticRow] = &[
    MagneticRow {
        code: "ECIN_01",
        name: "Low current (low level) wirewound inductor",
        lambda0: 0.025,
        g_thel: 0.01,
        g_tcy: 0.73,
        g_mech: 0.26,
        typical_rise: DeltaT(10.0),
        c_sensitivity: 4.05,
    },
    MagneticRow {
        code: "ECIN_02",
        name: "High current (power) wirewound inductor",
        lambda0: 0.05,
        g_thel: 0.09,
        g_tcy: 0.79,
        g_mech: 0.12,
        typical_rise: DeltaT(30.0),
        c_sensitivity: 8.05,
    },
    MagneticRow {
        code: "ECIN_03",
        name: "Multi-layer (ceramic chip) inductor",
        lambda0: 0.05,
        g_thel: 0.71,
        g_tcy: 0.28,
        g_mech: 0.01,
        typical_rise: DeltaT(10.0),
        c_sensitivity: 4.40,
    },
    MagneticRow {
        code: "ECIN_04",
        name: "Transformer, low power (low level)",
        lambda0: 0.125,
        g_thel: 0.01,
        g_tcy: 0.73,
        g_mech: 0.26,
        typical_rise: DeltaT(10.0),
        c_sensitivity: 6.90,
    },
    MagneticRow {
        code: "ECIN_05",
        name: "Transformer, high power",
        lambda0: 0.25,
        g_thel: 0.15,
        g_tcy: 0.69,
        g_mech: 0.16,
        typical_rise: DeltaT(30.0),
        c_sensitivity: 6.80,
    },
];

pub fn magnetic(code: &str) -> Option<&'static MagneticRow> {
    MAGNETICS.iter().find(|r| r.code == code)
}
