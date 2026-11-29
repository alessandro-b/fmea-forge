//! fides-core — the FIDES 2009 Edition A calculation engine (brief §2.4).
//!
//! Pure functions over the `model` types: no I/O, no serde, deterministic
//! bit-for-bit (sequential f64 arithmetic, fixed iteration order). Every
//! formula carries a citation `extracted/<file>#p.NN` pointing into the
//! VERIFIED extraction of the Guide (FIDES 2009, user sign-off
//! 2026-03-21); the Guide page NN is the ultimate authority. The
//! implemented model is specified and signed in `SPEC-CALC.md`; the eight+
//! settled interpretations live in SPEC-CALC §9 and `docs/discrepancies/`.
//!
//! Module map (mirrors the Guide's structure, brief §6):
//! - [`stress`] — the five common acceleration building blocks (Guide §II.2)
//! - [`process`] — Π_PM / Π_Process / Π_Process_ASIC (Guide §I.1.9, sheets)
//! - [`induced`] — Π_placement / Π_application / Π_ruggedising / Π_induced
//! - [`context`] — validated per-phase context (domains → typed errors)
//! - [`data`] — the Guide's constant tables, one module per family
//! - [`families`] — one module per component family (Guide §III sheets)
//! - [`engine`] — `PredictionEngine` trait + the FIDES 2009 implementation

pub mod context;
pub mod contributions;
pub mod data;
pub mod engine;
pub mod error;
pub mod families;
pub mod induced;
pub mod process;
pub mod stress;

pub use contributions::StressBreakdown;
pub use engine::{Fides2009, Prediction, PredictionEngine, SystemPrediction};
pub use error::EngineError;

/// Engine identification stamped into every report (brief §5 DoD).
pub const ENGINE_NAME: &str = "fides-core";
pub const GUIDE_EDITION: &str = "FIDES 2009 Edition A (September 2010)";
pub const ENGINE_VERSION: &str = env!("CARGO_PKG_VERSION");
