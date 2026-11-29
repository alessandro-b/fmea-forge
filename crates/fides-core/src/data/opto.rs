//! Optocoupler basic failure rates (FIDES 2009,
//! VERIFIED; matched against the reference dataset and golden OK1).

/// C_sensitivity for optocouplers (FIDES 2009).
pub const OPTO_C_SENSITIVITY: f64 = 5.20;

/// Thermal activation coefficient: 0.4 per the chip table, NOT the 0.7
/// printed in the FIDES 2009 formula — Guide typo settled empirically
/// (docs/discrepancies/003; golden OK1 exact with 0.4).
pub const OPTO_THERMAL_EA: f64 = 0.4;

/// Chip rows: (code, description, λ_0TH, λ_0TCy_Chip, λ_0Chip_Mech)
/// — the FIDES 2009 Guide table; ×√N when N optocouplers share a case.
pub const OPTO_CHIPS: &[(&str, &str, f64, f64, f64)] = &[
    ("ECOP_01", "Optocoupler with photodiode", 0.05, 0.01, 0.005),
    (
        "ECOP_02",
        "Optocoupler with phototransistor",
        0.11,
        0.021,
        0.011,
    ),
];

/// Case codes ECOP_03..ECOP_11 map one-to-one onto the discrete case groups
/// ECDS_01..ECDS_09 (FIDES 2009 note: case λ_0 values come from the
/// discrete/IC tables; catalogue order verified against the Constant sheet).
pub fn opto_case_to_ds(code: &str) -> Option<&'static str> {
    match code {
        "ECOP_03" => Some("ECDS_01"),
        "ECOP_04" => Some("ECDS_02"),
        "ECOP_05" => Some("ECDS_03"),
        "ECOP_06" => Some("ECDS_04"),
        "ECOP_07" => Some("ECDS_05"),
        "ECOP_08" => Some("ECDS_06"),
        "ECOP_09" => Some("ECDS_07"),
        "ECOP_10" => Some("ECDS_08"),
        "ECOP_11" => Some("ECDS_09"),
        _ => None,
    }
}

/// Returns (λ_0TH, λ_0TCy_Chip, λ_0Chip_Mech).
pub fn opto_chip(code: &str) -> Option<(f64, f64, f64)> {
    OPTO_CHIPS
        .iter()
        .find(|(c, ..)| *c == code)
        .map(|&(_, _, a, b, m)| (a, b, m))
}
