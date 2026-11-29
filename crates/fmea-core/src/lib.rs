//! fmea-core — deterministic FMEA computations (Phase 2).
//!
//! Same purity rules as fides-core (brief §2.1): pure functions, no I/O,
//! bit-for-bit deterministic. This crate turns computed component failure
//! rates into the FMEA quantities:
//!
//! - λ per cause (component links × shares),
//! - probability of failure over the service life,
//! - the derived Occurrence class via the project's documented mapping
//!   (`docs/lambda-to-occurrence.md`),
//! - RPN = S × O × D.
//!
//! It also ships the failure-mode distribution reference catalogue
//! ([`catalogue`]) used to split a component λ across its physical failure
//! modes.

pub mod catalogue;
pub mod derive;
pub mod error;
pub mod fmeda;

pub use derive::{compute_fmea, CauseResult, FmeaResults, ModeResult};
pub use error::FmeaError;
pub use fmeda::{compute_fmeda, FmedaEntry, FmedaResult};
