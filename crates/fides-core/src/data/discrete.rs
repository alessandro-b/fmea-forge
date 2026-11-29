//! Discrete-semiconductor basic failure rates
//! (FIDES 2009, VERIFIED; values matched
//! against the reference dataset and the golden cases D1/D10/D25/D30/D31/D32).

/// C_sensitivity for discrete semiconductors (FIDES 2009).
pub const DS_C_SENSITIVITY: f64 = 5.20;

/// Case-group row: (code, description, λ_0RH, λ_0TCy_Case,
/// λ_0TCy_SolderJoints, λ_0Mechanical) — the FIDES 2009 Guide table.
/// λ_0RH = 0 encodes hermetically sealed cases (glass, metal — FIDES 2009 note).
pub struct DsCase {
    pub code: &'static str,
    pub name: &'static str,
    pub rh: f64,
    pub tcy_case: f64,
    pub tcy_solder: f64,
    pub mech: f64,
}

pub const DS_CASES: &[DsCase] = &[
    DsCase {
        code: "ECDS_01",
        name: "Through hole, small signal, plastic (DOxx, TO92, ...)",
        rh: 0.0310,
        tcy_case: 0.00110,
        tcy_solder: 0.0055,
        mech: 0.00011,
    },
    DsCase {
        code: "ECDS_02",
        name: "SMD, small signal, L-lead, plastic (SOT23, SOD123, ...)",
        rh: 0.0055,
        tcy_case: 0.00057,
        tcy_solder: 0.00285,
        mech: 0.000057,
    },
    DsCase {
        code: "ECDS_03",
        name: "SMD, medium power, small heat sink, L-lead, plastic (SOT223, SOT89, ...)",
        rh: 0.0126,
        tcy_case: 0.00091,
        tcy_solder: 0.00455,
        mech: 0.000091,
    },
    DsCase {
        code: "ECDS_04",
        name: "Through hole, power, plastic (TO218, TO220, TO247, ...)",
        rh: 0.0589,
        tcy_case: 0.00303,
        tcy_solder: 0.01515,
        mech: 0.0003,
    },
    DsCase {
        code: "ECDS_05",
        name: "SMD, small signal, C-lead, plastic (SOD6, SOD15)",
        rh: 0.0124,
        tcy_case: 0.00091,
        tcy_solder: 0.00455,
        mech: 0.00009,
    },
    DsCase {
        code: "ECDS_06",
        name: "SMD, power, large heat sink, L-lead, plastic (DPAK, D2PAK, D3PAK)",
        rh: 0.0335,
        tcy_case: 0.00413,
        tcy_solder: 0.02065,
        mech: 0.00041,
    },
    DsCase {
        code: "ECDS_07",
        name: "SMD, high power, screw, plastic (ISOTOP)",
        rh: 0.99,
        tcy_case: 0.03333,
        tcy_solder: 0.16665,
        mech: 0.0033,
    },
    DsCase {
        code: "ECDS_08",
        name: "SMD, hermetically sealed glass (SOD80, SOD87)",
        rh: 0.0,
        tcy_case: 0.00781,
        tcy_solder: 0.03905,
        mech: 0.00078,
    },
    DsCase {
        code: "ECDS_09",
        name: "Through hole, metal (TO18, TO39, TO52)",
        rh: 0.0,
        tcy_case: 0.0101,
        tcy_solder: 0.0505,
        mech: 0.00101,
    },
];

/// Chip row: (code, description, λ_0TH, is_signal_diode) — the FIDES 2009 Guide
/// tables. `is_signal_diode` selects the Π_El branch of the thermal factor
/// (FIDES 2009: signal diodes up to 1 A only).
///
/// NOTE on codes: the reference implementation catalogue order for the transistor rows
/// differs from the Guide's print order (ECDS_18 = JFET, 19 = MOS < 5 W,
/// 20 = bipolar < 5 W); the λ_0TH values are bound to the chip TYPE, which
/// is what this table encodes (SPEC-CALC §9, interpretation 9; validated by
/// golden D32).
pub const DS_CHIPS: &[(&str, &str, f64, bool)] = &[
    (
        "ECDS_10",
        "Signal diodes up to 1A (PIN, Schottky, signal, varactor)",
        0.0044,
        true,
    ),
    ("ECDS_11", "Rectifying diodes 1A to 3A", 0.0100, false),
    (
        "ECDS_12",
        "Zener regulation diodes up to 1.5W",
        0.0080,
        false,
    ),
    (
        "ECDS_13",
        "Protection diodes up to 3kW (TVS)",
        0.0210,
        false,
    ),
    ("ECDS_14", "Thyristors, triacs more than 3A", 0.1976, false),
    ("ECDS_15", "Rectifying diodes > 3A", 0.1574, false),
    (
        "ECDS_16",
        "Zener regulation diodes more than 1.5W",
        0.0954,
        false,
    ),
    (
        "ECDS_17",
        "Protection diodes more than 3kW (TVS)",
        1.4980,
        false,
    ),
    ("ECDS_18", "Silicon JFET < 5W", 0.0143, false),
    ("ECDS_19", "Silicon MOS < 5W", 0.0145, false),
    ("ECDS_20", "Silicon bipolar < 5W", 0.0138, false),
    ("ECDS_21", "Silicon bipolar > 5W", 0.0478, false),
    ("ECDS_22", "Silicon MOS > 5W", 0.0202, false),
    ("ECDS_23", "IGBT", 0.3021, false),
];

pub fn ds_case(code: &str) -> Option<&'static DsCase> {
    DS_CASES.iter().find(|c| c.code == code)
}

/// Returns (λ_0TH, is_signal_diode).
pub fn ds_chip(code: &str) -> Option<(f64, bool)> {
    DS_CHIPS
        .iter()
        .find(|(c, _, _, _)| *c == code)
        .map(|&(_, _, v, s)| (v, s))
}
