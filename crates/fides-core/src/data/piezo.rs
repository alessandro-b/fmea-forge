//! Piezoelectric-component basic failure rates
//! (FIDES 2009, VERIFIED; matched against
//! the reference dataset and golden X1).

pub struct PiezoRow {
    pub code: &'static str,
    pub name: &'static str,
    pub lambda0: f64,
    pub g_thel: f64,
    pub g_tcy: f64,
    pub g_mech: f64,
    pub g_rh: f64,
    /// Oscillators carry the I_output rating check; resonators do not
    /// (Π_rating_EL table, FIDES 2009).
    pub is_oscillator: bool,
    pub c_sensitivity: f64,
}

pub const PIEZOS: &[PiezoRow] = &[
    PiezoRow {
        code: "ECPZ_01",
        name: "Quartz resonator, through-hole HCxx case",
        lambda0: 0.82,
        g_thel: 0.16,
        g_tcy: 0.46,
        g_mech: 0.27,
        g_rh: 0.11,
        is_oscillator: false,
        c_sensitivity: 4.55,
    },
    PiezoRow {
        code: "ECPZ_02",
        name: "Quartz resonator, surface mounted",
        lambda0: 0.79,
        g_thel: 0.16,
        g_tcy: 0.59,
        g_mech: 0.15,
        g_rh: 0.1,
        is_oscillator: false,
        c_sensitivity: 4.55,
    },
    PiezoRow {
        code: "ECPZ_03",
        name: "Quartz oscillator, through-hole XO case",
        lambda0: 1.6,
        g_thel: 0.32,
        g_tcy: 0.42,
        g_mech: 0.14,
        g_rh: 0.12,
        is_oscillator: true,
        c_sensitivity: 8.10,
    },
    PiezoRow {
        code: "ECPZ_04",
        name: "Quartz oscillator, surface-mounted XO/MCSO case",
        lambda0: 1.63,
        g_thel: 0.31,
        g_tcy: 0.53,
        g_mech: 0.07,
        g_rh: 0.09,
        is_oscillator: true,
        c_sensitivity: 8.10,
    },
];

pub fn piezo(code: &str) -> Option<&'static PiezoRow> {
    PIEZOS.iter().find(|r| r.code == code)
}
