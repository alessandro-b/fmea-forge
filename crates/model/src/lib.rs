//! Domain data model for fmea-forge (brief section 2.4, crate `model`).
//!
//! This crate defines the typed vocabulary shared by the FIDES engine and the
//! CLI: physical units as newtypes (passing the wrong unit is a compile
//! error), the mission profile, and the component (BOM item) description.
//!
//! Design rules:
//! - No I/O and no computation here beyond trivial accessors/validation.
//! - `serde` derives are feature-gated (`serde`) so the calculation path
//!   (fides-core, which depends on this crate with default features off)
//!   never links serde (brief section 2.1).
//! - Genericity directive (SPEC-CALC section 0-bis): nothing in this crate is
//!   specific to any single validation case — arbitrary phase counts, every
//!   Guide subtype, imposed and detailed Pi methods.

pub mod component;
pub mod fmea;
pub mod profile;
pub mod project;
pub mod units;
pub mod wire;

pub use component::*;
pub use profile::*;
pub use project::*;
pub use units::*;
