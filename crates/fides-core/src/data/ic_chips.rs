//! IC and ASIC chip basic failure rates λ_0TH.
//!
//! IC table: FIDES 2009 (codes
//! ECIC_57..63 per the reference implementation catalogue order, values verified vs the
//! Guide table). ASIC table: FIDES 2009
//! (ECAS_01..05, verified vs the reference dataset).

/// C_sensitivity for integrated circuits (FIDES 2009); ASICs use the IC
/// physical model and the same value (FIDES 2009, SPEC-CALC §6.2).
pub const IC_C_SENSITIVITY: f64 = 6.30;

/// (code, description, λ_0TH) — the FIDES 2009 Guide table.
pub const IC_CHIPS: &[(&str, &str, f64)] = &[
    ("ECIC_57", "FPGA, CPLD, FPGA Antifuse, PAL", 0.166),
    (
        "ECIC_58",
        "Analogue and Hybrid circuit (MOS, bipolar, BiCMOS)",
        0.123,
    ),
    ("ECIC_59", "Microprocessor, Microcontroller, DSP", 0.075),
    ("ECIC_60", "Flash, EEPROM, EPROM", 0.060),
    ("ECIC_61", "SRAM", 0.055),
    ("ECIC_62", "DRAM", 0.047),
    ("ECIC_63", "Digital circuit (MOS, bipolar, BiCMOS)", 0.021),
];

/// (code, description, λ_0TH) — ASIC chip table, the FIDES 2009 Guide.
pub const ASIC_CHIPS: &[(&str, &str, f64)] = &[
    ("ECAS_01", "Digital ASIC, simple function (MOS)", 0.021),
    (
        "ECAS_02",
        "Digital ASIC, complex function (MOS, IP/uP core, memory)",
        0.075,
    ),
    ("ECAS_03", "Analogue, mixed ASIC (MOS)", 0.123),
    ("ECAS_04", "Digital ASIC (bipolar, BiCMOS)", 0.021),
    ("ECAS_05", "Mixed, analogue ASIC (bipolar, BiCMOS)", 0.123),
];

pub fn ic_chip(code: &str) -> Option<f64> {
    IC_CHIPS
        .iter()
        .find(|(c, _, _)| *c == code)
        .map(|&(_, _, v)| v)
}

pub fn asic_chip(code: &str) -> Option<f64> {
    ASIC_CHIPS
        .iter()
        .find(|(c, _, _)| *c == code)
        .map(|&(_, _, v)| v)
}
