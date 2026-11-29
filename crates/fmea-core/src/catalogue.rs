//! Failure-mode distribution reference catalogue.
//!
//! Normalized failure-mode shares per component family, for splitting a
//! component λ across its physical failure modes when the analyst has no
//! better (part-specific) data. These are REFERENCE DEFAULTS, not FIDES
//! data: the analyst may override any share in the FMEA definition.
//!
//! Source: the NAVSEA SD-18 / RAC "Failure Mode Distributions" tables
//! (compiled from MIL-HDBK-978, MIL-HDBK-338, RAC Toolkit/FMECA — see
//! the failure-mechanism workbooks`),
//! as applied by the reference FMEDA (the reference FMEDA workbook, values verified
//! against that workbook in `docs/verification/reference-material-crosscheck.md`).

/// One family's normalized failure-mode split: (mode label, share).
/// Shares sum to 1.0.
pub struct ModeDistribution {
    /// Family/type this row applies to (human wording, matched manually by
    /// the analyst — this catalogue is advisory).
    pub applies_to: &'static str,
    pub modes: &'static [(&'static str, f64)],
}

pub const MODE_DISTRIBUTIONS: &[ModeDistribution] = &[
    ModeDistribution {
        applies_to: "Resistive chip / ferrite bead (ECRE_06 style)",
        modes: &[
            ("open circuit", 0.59),
            ("short circuit", 0.36),
            ("parameter change", 0.05),
        ],
    },
    ModeDistribution {
        applies_to: "Varistor (MOV, analysed as resistive chip)",
        modes: &[
            ("open circuit", 0.15),
            ("short circuit", 0.35),
            ("parameter change", 0.50),
        ],
    },
    ModeDistribution {
        applies_to: "Ceramic capacitor",
        modes: &[
            ("open circuit", 0.22),
            ("short circuit", 0.49),
            ("parameter change", 0.29),
        ],
    },
    ModeDistribution {
        applies_to: "Aluminium electrolytic capacitor",
        modes: &[
            ("open circuit", 0.35),
            ("short circuit", 0.53),
            ("parameter change", 0.12),
        ],
    },
    ModeDistribution {
        applies_to: "Diode, general purpose / rectifying",
        modes: &[
            ("open circuit", 0.36),
            ("short circuit", 0.49),
            ("parameter change", 0.15),
        ],
    },
    ModeDistribution {
        applies_to: "Diode, zener (voltage reference)",
        modes: &[
            ("open circuit", 0.18),
            ("short circuit", 0.13),
            ("parameter change", 0.69),
        ],
    },
    ModeDistribution {
        applies_to: "Diode, small signal",
        modes: &[
            ("open circuit", 0.24),
            ("short circuit", 0.18),
            ("parameter change", 0.58),
        ],
    },
    ModeDistribution {
        applies_to: "Inductor / common-mode choke",
        modes: &[
            ("open circuit", 0.42),
            ("short circuit", 0.42),
            ("parameter change", 0.16),
        ],
    },
    ModeDistribution {
        applies_to: "Connector",
        modes: &[
            ("open circuit", 0.61),
            ("short circuit", 0.23),
            ("poor contact", 0.16),
        ],
    },
    ModeDistribution {
        applies_to: "Integrated circuit (digital/analogue)",
        modes: &[("improper output", 0.77), ("no output", 0.23)],
    },
    ModeDistribution {
        applies_to: "Quartz oscillator",
        modes: &[("no output", 0.90), ("frequency drift", 0.10)],
    },
];

/// Find catalogue rows whose description contains the query
/// (case-insensitive) — a convenience for the CLI listing.
pub fn lookup(query: &str) -> Vec<&'static ModeDistribution> {
    let q = query.to_ascii_lowercase();
    MODE_DISTRIBUTIONS
        .iter()
        .filter(|d| d.applies_to.to_ascii_lowercase().contains(&q))
        .collect()
}
