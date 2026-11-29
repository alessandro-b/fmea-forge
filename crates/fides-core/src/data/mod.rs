//! The Guide's constant tables, one module per family (brief §6: the file
//! tree reads like the Guide's table of contents).
//!
//! Every value is transcribed from the VERIFIED extraction
//! (FIDES 2009) and cross-checked against the FIDES
//! reference XML data (the reference XML data: full
//! match on every family) plus the machine-precision golden reproduction
//! (`docs/verification/full-bom-recomputation.md`).

pub mod capacitor;
pub mod connector;
pub mod discrete;
pub mod ic_cases;
pub mod ic_chips;
pub mod led;
pub mod magnetic;
pub mod opto;
pub mod pcb;
pub mod piezo;
pub mod relay_switch;
pub mod resistor;
