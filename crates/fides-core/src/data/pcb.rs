//! PCB technology/class factors (FIDES 2009, VERIFIED;
//! matched against the reference dataset and the golden PCB case).

use model::component::{PcbClass, PcbTechnology};

/// C_sensitivity for PCBs (FIDES 2009).
pub const PCB_C_SENSITIVITY: f64 = 6.5;

/// Π_Techno-PCB (FIDES 2009).
pub fn pi_techno(t: PcbTechnology) -> f64 {
    match t {
        PcbTechnology::ThroughHoles => 0.25,
        PcbTechnology::BlindHoles => 0.5,
        PcbTechnology::MicroVia => 1.0,
        PcbTechnology::PadOnVia => 2.5,
    }
}

/// Π_Class by minimum conductor width / spacing (FIDES 2009). For a multilayer
/// board the densest area of the densest layer governs (FIDES 2009 note).
pub fn pi_class(c: PcbClass) -> f64 {
    match c {
        PcbClass::C800 => 1.0,
        PcbClass::C500 => 1.0,
        PcbClass::C310 => 2.0,
        PcbClass::C210 => 3.0,
        PcbClass::C150 => 4.0,
        PcbClass::C125 => 5.0,
        PcbClass::C100 => 6.0,
    }
}
