//! Discrete semiconductors (FIDES 2009,
//! SPEC-CALC §6.3; goldens D1/D10/D25/D30/D31/D32).
//!
//! ```text
//! bracket_i =   λ_0TH·√N · Π_El,i · ARR(0.7, T_J)   (op only)
//!             + λ_0TCy_Case · TCY_CASE_i
//!             + λ_0TCy_Solder · TCY_SOLDER_i
//!             + λ_0RH · Π_RH,i                       (non-op only)
//!             + λ_0Mech · MECH_i
//! ```
//! Π_El applies to signal diodes ≤ 1 A only (FIDES 2009):
//! `(V_applied/V_rated)^2.4` above a 0.3 ratio, `0.056` at or below; 1 for
//! every other chip type. Both branches validated by goldens D30/D31.

use model::component::DiscreteInputs;
use model::units::Fit;

use crate::context::ProfileContext;
use crate::contributions::StressBreakdown;
use crate::data::discrete::{ds_case, ds_chip, DS_C_SENSITIVITY};
use crate::error::EngineError;
use crate::families::{check_ratio, resolve};
use crate::stress::arrhenius;

/// Thermal activation coefficient for discretes (FIDES 2009).
pub const DS_THERMAL_EA: f64 = 0.7;

/// Π_El for signal diodes (FIDES 2009).
#[inline]
fn pi_el_signal_diode(v_ratio: f64) -> f64 {
    if v_ratio > 0.3 {
        v_ratio.powf(2.4)
    } else {
        0.056
    }
}

pub fn contributions(
    reference: &str,
    ctx: &ProfileContext,
    placement: f64,
    inputs: &DiscreteInputs,
) -> Result<StressBreakdown, EngineError> {
    let case = ds_case(&inputs.case.0).ok_or_else(|| EngineError::UnknownSubtype {
        reference: reference.to_string(),
        family: "discrete case",
        code: inputs.case.0.clone(),
    })?;
    let (lam_th_single, is_signal) =
        ds_chip(&inputs.chip.0).ok_or_else(|| EngineError::UnknownSubtype {
            reference: reference.to_string(),
            family: "discrete chip",
            code: inputs.chip.0.clone(),
        })?;
    if inputs.elements_in_case == 0 {
        return Err(EngineError::BadComponentCount {
            reference: reference.to_string(),
            what: "elements_in_case",
            value: inputs.elements_in_case,
        });
    }
    // N elements sharing one case: λ_0TH × √N (FIDES 2009).
    let lam_th = lam_th_single * f64::from(inputs.elements_in_case).sqrt();

    let rises = resolve(reference, &inputs.junction_rise, ctx.phases.len())?;
    let v_ratios = resolve(reference, &inputs.voltage_ratio, ctx.phases.len())?;

    let mut out = StressBreakdown::default();
    for (i, ph) in ctx.phases.iter().enumerate() {
        let ind = ctx.pi_induced(i, placement, DS_C_SENSITIVITY);
        let w = ph.weight * ind;
        if ph.operating {
            check_ratio(reference, "voltage_ratio", v_ratios[i])?;
            let pi_el = if is_signal {
                pi_el_signal_diode(v_ratios[i])
            } else {
                1.0
            };
            let t_j = ph.ambient.plus(rises[i]);
            out.thermal += Fit(w * lam_th * pi_el * arrhenius(DS_THERMAL_EA, t_j));
        } else {
            out.humidity += Fit(w * case.rh * ph.rh_components);
        }
        out.thermal_cycling +=
            Fit(w * (case.tcy_case * ph.tcy_case + case.tcy_solder * ph.tcy_solder));
        out.mechanical += Fit(w * case.mech * ph.mech);
    }
    Ok(out)
}
