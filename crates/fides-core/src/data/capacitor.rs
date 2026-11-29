//! Capacitor basic failure rates: ceramic (FIDES 2009),
//! aluminium (FIDES 2009) and tantalum (FIDES 2009). All VERIFIED
//! and matched against the reference dataset plus goldens
//! C1..C89 / CT1 / CT2.

/// One capacitor subtype row: the thermo-electrical factor is
/// `γ_TH-EL · ((1/S_ref)·V_applied/V_rated)³ · ARR(Ea, T_board)`
/// (FIDES 2009 and identical forms on the aluminium/tantalum sheets).
pub struct CapacitorRow {
    pub code: &'static str,
    pub name: &'static str,
    pub lambda0: f64,
    /// Activation energy Ea (eV).
    pub ea: f64,
    /// S_reference — reference level for the electrical stress.
    pub s_ref: f64,
    pub g_thel: f64,
    pub g_tcy: f64,
    pub g_mech: f64,
    pub c_sensitivity: f64,
}

/// Ceramic capacitors — the FIDES 2009 Guide (Ea = 0.1, S_ref = 0.3, C_sens = 6.05).
pub const CERAMIC: &[CapacitorRow] = &[
    CapacitorRow {
        code: "ECCC_01",
        name: "Type I, low CV product",
        lambda0: 0.03,
        ea: 0.1,
        s_ref: 0.3,
        g_thel: 0.70,
        g_tcy: 0.28,
        g_mech: 0.02,
        c_sensitivity: 6.05,
    },
    CapacitorRow {
        code: "ECCC_02",
        name: "Type I, medium CV product",
        lambda0: 0.05,
        ea: 0.1,
        s_ref: 0.3,
        g_thel: 0.70,
        g_tcy: 0.28,
        g_mech: 0.02,
        c_sensitivity: 6.05,
    },
    CapacitorRow {
        code: "ECCC_03",
        name: "Type I, high CV product",
        lambda0: 0.40,
        ea: 0.1,
        s_ref: 0.3,
        g_thel: 0.69,
        g_tcy: 0.26,
        g_mech: 0.05,
        c_sensitivity: 6.05,
    },
    CapacitorRow {
        code: "ECCC_04",
        name: "Type II, low CV product",
        lambda0: 0.08,
        ea: 0.1,
        s_ref: 0.3,
        g_thel: 0.70,
        g_tcy: 0.28,
        g_mech: 0.02,
        c_sensitivity: 6.05,
    },
    CapacitorRow {
        code: "ECCC_05",
        name: "Type II, medium CV product",
        lambda0: 0.15,
        ea: 0.1,
        s_ref: 0.3,
        g_thel: 0.70,
        g_tcy: 0.28,
        g_mech: 0.02,
        c_sensitivity: 6.05,
    },
    CapacitorRow {
        code: "ECCC_06",
        name: "Type II, high CV product",
        lambda0: 1.20,
        ea: 0.1,
        s_ref: 0.3,
        g_thel: 0.44,
        g_tcy: 0.51,
        g_mech: 0.05,
        c_sensitivity: 6.05,
    },
    CapacitorRow {
        code: "ECCC_07",
        name: "Polymer terminations, Type II, low CV",
        lambda0: 0.08,
        ea: 0.1,
        s_ref: 0.3,
        g_thel: 0.70,
        g_tcy: 0.28,
        g_mech: 0.02,
        c_sensitivity: 6.05,
    },
    CapacitorRow {
        code: "ECCC_08",
        name: "Polymer terminations, Type II, medium/high CV",
        lambda0: 0.15,
        ea: 0.1,
        s_ref: 0.3,
        g_thel: 0.70,
        g_tcy: 0.28,
        g_mech: 0.02,
        c_sensitivity: 6.05,
    },
];

/// Aluminium capacitors — the FIDES 2009 Guide (Ea = 0.40, C_sens = 6.40; limited-life
/// warning carried by the family model).
pub const ALUMINIUM: &[CapacitorRow] = &[
    CapacitorRow {
        code: "ECAC_01",
        name: "Aluminium liquid electrolyte capacitor",
        lambda0: 0.21,
        ea: 0.40,
        s_ref: 0.5,
        g_thel: 0.85,
        g_tcy: 0.14,
        g_mech: 0.01,
        c_sensitivity: 6.40,
    },
    CapacitorRow {
        code: "ECAC_02",
        name: "Aluminium solid electrolyte capacitor",
        lambda0: 0.4,
        ea: 0.40,
        s_ref: 0.55,
        g_thel: 0.85,
        g_tcy: 0.14,
        g_mech: 0.01,
        c_sensitivity: 6.40,
    },
];

/// Tantalum capacitors — the FIDES 2009 Guide (Ea = 0.15; gel S_ref 0.6, solid 0.4;
/// C_sens = 6.95).
pub const TANTALUM: &[CapacitorRow] = &[
    CapacitorRow {
        code: "ECTC_01",
        name: "Wet, silver case, sealed by elastomer",
        lambda0: 0.77,
        ea: 0.15,
        s_ref: 0.6,
        g_thel: 0.87,
        g_tcy: 0.01,
        g_mech: 0.12,
        c_sensitivity: 6.95,
    },
    CapacitorRow {
        code: "ECTC_02",
        name: "Wet, silver case, sealed by glass beads",
        lambda0: 0.33,
        ea: 0.15,
        s_ref: 0.6,
        g_thel: 0.81,
        g_tcy: 0.01,
        g_mech: 0.18,
        c_sensitivity: 6.95,
    },
    CapacitorRow {
        code: "ECTC_03",
        name: "Wet bead, tantalum case, sealed by glass beads",
        lambda0: 0.05,
        ea: 0.15,
        s_ref: 0.6,
        g_thel: 0.88,
        g_tcy: 0.04,
        g_mech: 0.08,
        c_sensitivity: 6.95,
    },
    CapacitorRow {
        code: "ECTC_04",
        name: "Dry, drop packaging",
        lambda0: 1.09,
        ea: 0.15,
        s_ref: 0.4,
        g_thel: 0.86,
        g_tcy: 0.12,
        g_mech: 0.02,
        c_sensitivity: 6.95,
    },
    CapacitorRow {
        code: "ECTC_05",
        name: "Dry, SMD packaging",
        lambda0: 0.54,
        ea: 0.15,
        s_ref: 0.4,
        g_thel: 0.84,
        g_tcy: 0.14,
        g_mech: 0.02,
        c_sensitivity: 6.95,
    },
    CapacitorRow {
        code: "ECTC_06",
        name: "Dry, axial metal packaging",
        lambda0: 0.25,
        ea: 0.15,
        s_ref: 0.4,
        g_thel: 0.94,
        g_tcy: 0.04,
        g_mech: 0.02,
        c_sensitivity: 6.95,
    },
];

pub fn ceramic(code: &str) -> Option<&'static CapacitorRow> {
    CERAMIC.iter().find(|r| r.code == code)
}

pub fn aluminium(code: &str) -> Option<&'static CapacitorRow> {
    ALUMINIUM.iter().find(|r| r.code == code)
}

pub fn tantalum(code: &str) -> Option<&'static CapacitorRow> {
    TANTALUM.iter().find(|r| r.code == code)
}
