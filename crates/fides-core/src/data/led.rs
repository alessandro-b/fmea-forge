//! LED basic failure rates (FIDES 2009, VERIFIED; matched
//! against the reference dataset and goldens LED1/LED2).

/// C_sensitivity for LEDs (FIDES 2009).
pub const LED_C_SENSITIVITY: f64 = 4.85;

/// Thermal activation coefficient for LEDs: 0.4, not the 0.7 of ICs and
/// discretes (FIDES 2009, SPEC-CALC §6.4).
pub const LED_THERMAL_EA: f64 = 0.4;

/// Case row (code, description, λ_0RH, λ_0TCy_Case, λ_0TCy_SolderJoints,
/// λ_0Mechanical) — the FIDES 2009 Guide table.
pub struct LedCase {
    pub code: &'static str,
    pub name: &'static str,
    pub rh: f64,
    pub tcy_case: f64,
    pub tcy_solder: f64,
    pub mech: f64,
}

pub const LED_CASES: &[LedCase] = &[
    LedCase {
        code: "ECLE_01",
        name: "Through hole T1-x plastic, 2-4 pins (IF<150mA)",
        rh: 0.0034,
        tcy_case: 0.0104,
        tcy_solder: 0.0520,
        mech: 0.0052,
    },
    LedCase {
        code: "ECLE_02",
        name: "Through hole High flux plastic, 4 pins (IF<150mA)",
        rh: 0.0034,
        tcy_case: 0.0104,
        tcy_solder: 0.0520,
        mech: 0.0052,
    },
    LedCase {
        code: "ECLE_03",
        name: "SMD Chip plastic, 2 pins (IF<150mA)",
        rh: 0.0034,
        tcy_case: 0.0104,
        tcy_solder: 0.0520,
        mech: 0.0052,
    },
    LedCase {
        code: "ECLE_04",
        name: "SMD PLCC plastic, mini 2 pins (IF<150mA)",
        rh: 0.0034,
        tcy_case: 0.0104,
        tcy_solder: 0.0520,
        mech: 0.0052,
    },
    LedCase {
        code: "ECLE_05",
        name: "SMD PLCC plastic, 2 pins (IF<150mA)",
        rh: 0.0034,
        tcy_case: 0.0104,
        tcy_solder: 0.0520,
        mech: 0.0052,
    },
    LedCase {
        code: "ECLE_06",
        name: "SMD PLCC plastic, 3 pins (IF<150mA)",
        rh: 0.0034,
        tcy_case: 0.0104,
        tcy_solder: 0.0520,
        mech: 0.0052,
    },
    LedCase {
        code: "ECLE_07",
        name: "SMD PLCC plastic, 4 pins (IF<150mA)",
        rh: 0.0034,
        tcy_case: 0.0104,
        tcy_solder: 0.0520,
        mech: 0.0052,
    },
    LedCase {
        code: "ECLE_08",
        name: "SMD PLCC plastic, 6 pins (IF<150mA)",
        rh: 0.0034,
        tcy_case: 0.0104,
        tcy_solder: 0.0520,
        mech: 0.0052,
    },
    LedCase {
        code: "ECLE_09",
        name: "SMD Round plastic, 2 pins (IF<150mA)",
        rh: 0.0034,
        tcy_case: 0.0104,
        tcy_solder: 0.1560,
        mech: 0.0624,
    },
    LedCase {
        code: "ECLE_10",
        name: "SMD LGA plastic, 2 pins (IF<150mA)",
        rh: 0.0034,
        tcy_case: 0.0104,
        tcy_solder: 0.2080,
        mech: 0.0832,
    },
    LedCase {
        code: "ECLE_11",
        name: "SMD LGA ceramic, 2 pins (IF<150mA)",
        rh: 0.0034,
        tcy_case: 0.0104,
        tcy_solder: 0.3640,
        mech: 0.1820,
    },
    LedCase {
        code: "ECLE_12",
        name: "SMD Other plastic (IF<150mA)",
        rh: 0.0034,
        tcy_case: 0.0104,
        tcy_solder: 0.1560,
        mech: 0.0624,
    },
    LedCase {
        code: "ECLE_13",
        name: "SMD Other ceramic (IF<150mA)",
        rh: 0.0034,
        tcy_case: 0.0104,
        tcy_solder: 0.3640,
        mech: 0.1820,
    },
    LedCase {
        code: "ECLE_14",
        name: "SMD plastic (IF>=150mA)",
        rh: 0.0031,
        tcy_case: 0.0042,
        tcy_solder: 0.0420,
        mech: 0.0064,
    },
    LedCase {
        code: "ECLE_15",
        name: "SMD ceramic (IF>=150mA)",
        rh: 0.0031,
        tcy_case: 0.0042,
        tcy_solder: 0.1470,
        mech: 0.0735,
    },
];

/// Chip rows: colour 0.01 / white 0.05 (FIDES 2009; λ_0TH × √N when N diodes
/// share a case; a 3-colour white LED uses the white value directly).
pub const LED_CHIPS: &[(&str, &str, f64)] =
    &[("ECLE_16", "Colour", 0.01), ("ECLE_17", "White", 0.05)];

pub fn led_case(code: &str) -> Option<&'static LedCase> {
    LED_CASES.iter().find(|c| c.code == code)
}

pub fn led_chip(code: &str) -> Option<f64> {
    LED_CHIPS
        .iter()
        .find(|(c, _, _)| *c == code)
        .map(|&(_, _, v)| v)
}
