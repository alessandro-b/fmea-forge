//! Family models — one module per component family, mirroring the Guide's
//! §III calculation sheets (brief §6: a reader looking for "how is the
//! thermal-cycling term computed for family X" finds it from the file tree).
//!
//! Every function returns the component's PHYSICAL failure-rate
//! decomposition λ_Physical with Π_induced applied per phase; the engine
//! then scales by Π_PM · Π_Process (FIDES 2009).

pub mod asic;
pub mod capacitor;
pub mod connector;
pub mod discrete;
pub mod fuse;
pub mod integrated_circuit;
pub mod led;
pub mod magnetic;
pub mod optocoupler;
pub mod pcb;
pub mod piezo;
pub mod relay;
pub mod resistor;
pub mod switch;

use model::component::PerPhase;

use crate::error::EngineError;

/// Resolve a [`PerPhase`] input against the profile length, converting the
/// index error into the engine's typed error.
pub(crate) fn resolve<T: Copy>(
    reference: &str,
    per_phase: &PerPhase<T>,
    phases: usize,
) -> Result<Vec<T>, EngineError> {
    per_phase
        .resolve(phases)
        .map_err(|index| EngineError::OverridePhase {
            reference: reference.to_string(),
            index,
            phases,
        })
}

/// Validate a ratio-like input (≥ 0 and finite).
pub(crate) fn check_ratio(reference: &str, what: &'static str, v: f64) -> Result<(), EngineError> {
    if !v.is_finite() || v < 0.0 {
        return Err(EngineError::BadComponentValue {
            reference: reference.to_string(),
            what,
            value: v,
        });
    }
    Ok(())
}
