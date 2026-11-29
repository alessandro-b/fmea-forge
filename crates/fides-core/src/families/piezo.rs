//! Piezoelectric components (FIDES 2009,
//! SPEC-CALC §6.12; golden X1).
//!
//! ```text
//! bracket_i = λ_0 · ( γ_TH-EL · Π_rating_TH · Π_rating_EL   (op only)
//!                   + γ_TCy · TCY_SOLDER_i + γ_Mech · MECH_i
//!                   + γ_RH · Π_RH,i )                        (RH non-op only)
//! ```
//! Rating factors (FIDES 2009): Π_rating_TH = 5 when the board runs within
//! 40 °C of the manufacturer maximum, else 1; Π_rating_EL = 5 for an
//! oscillator loaded at ≥ 80 % of its output capability, else 1 (resonators
//! always 1).

use model::component::PiezoInputs;
use model::units::Fit;

use crate::context::ProfileContext;
use crate::contributions::StressBreakdown;
use crate::data::piezo::piezo as piezo_row;
use crate::error::EngineError;
use crate::families::{check_ratio, resolve};

pub fn contributions(
    reference: &str,
    ctx: &ProfileContext,
    placement: f64,
    inputs: &PiezoInputs,
) -> Result<StressBreakdown, EngineError> {
    let row = piezo_row(&inputs.subtype.0).ok_or_else(|| EngineError::UnknownSubtype {
        reference: reference.to_string(),
        family: "piezoelectric",
        code: inputs.subtype.0.clone(),
    })?;
    let i_ratios = resolve(reference, &inputs.output_current_ratio, ctx.phases.len())?;

    let mut out = StressBreakdown::default();
    for (i, ph) in ctx.phases.iter().enumerate() {
        let ind = ctx.pi_induced(i, placement, row.c_sensitivity);
        let w = ph.weight * row.lambda0 * ind;
        if ph.operating {
            // Π_rating_TH (FIDES 2009): margin to the manufacturer maximum.
            let rating_th = if ph.ambient.value() < inputs.t_max_manufacturer.value() - 40.0 {
                1.0
            } else {
                5.0
            };
            // Π_rating_EL (FIDES 2009): oscillators only.
            let rating_el = if row.is_oscillator {
                check_ratio(reference, "output_current_ratio", i_ratios[i])?;
                if i_ratios[i] < 0.8 {
                    1.0
                } else {
                    5.0
                }
            } else {
                1.0
            };
            out.thermo_electrical += Fit(w * row.g_thel * rating_th * rating_el);
        } else {
            out.humidity += Fit(w * row.g_rh * ph.rh_components);
        }
        out.thermal_cycling += Fit(w * row.g_tcy * ph.tcy_solder);
        out.mechanical += Fit(w * row.g_mech * ph.mech);
    }
    Ok(out)
}
