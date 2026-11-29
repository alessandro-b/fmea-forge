//! Resistors (FIDES 2009, SPEC-CALC §6.6; goldens
//! FB1 and the resistive chips of a full validation board).
//!
//! ```text
//! bracket_i = λ_0 · ( γ_TH-EL · Π_the,i + γ_TCy · TCY_SOLDER_i
//!                   + γ_Mech · MECH_i + γ_RH · Π_RH,i )
//! Π_the = e^(11604 · 0.15 · (1/293 − 1/(T + 273 + A·P/P_rated)))   (op only)
//! Π_RH  = RH_PECK(0.9)                                             (non-op only)
//! ```

use model::component::ResistorInputs;
use model::units::Fit;

use crate::context::ProfileContext;
use crate::contributions::StressBreakdown;
use crate::data::resistor::resistor as resistor_row;
use crate::error::EngineError;
use crate::families::{check_ratio, resolve};
use crate::stress::INV_BOLTZMANN;

/// Electrical-stress activation coefficient of the resistor thermo-electrical
/// factor (FIDES 2009).
const RESISTOR_THEL_EA: f64 = 0.15;

pub fn contributions(
    reference: &str,
    ctx: &ProfileContext,
    placement: f64,
    inputs: &ResistorInputs,
) -> Result<StressBreakdown, EngineError> {
    let row = resistor_row(&inputs.subtype.0).ok_or_else(|| EngineError::UnknownSubtype {
        reference: reference.to_string(),
        family: "resistor",
        code: inputs.subtype.0.clone(),
    })?;
    if inputs.network_size == 0 {
        return Err(EngineError::BadComponentCount {
            reference: reference.to_string(),
            what: "network_size",
            value: inputs.network_size,
        });
    }
    // SMD resistive network: λ_0 = 0.01 · √N_R (FIDES 2009); the table
    // row stores the 0.01 base, other subtypes use N_R = 1.
    let lambda0 = if row.code == "ECRE_07" {
        row.lambda0 * f64::from(inputs.network_size).sqrt()
    } else {
        row.lambda0
    };
    let p_ratios = resolve(reference, &inputs.power_ratio, ctx.phases.len())?;

    let mut out = StressBreakdown::default();
    for (i, ph) in ctx.phases.iter().enumerate() {
        let ind = ctx.pi_induced(i, placement, row.c_sensitivity);
        let w = ph.weight * lambda0 * ind;
        if ph.operating {
            check_ratio(reference, "power_ratio", p_ratios[i])?;
            // Internal hot-spot temperature T + A·P/P_rated (FIDES 2009).
            let t_internal = ph.ambient.value() + row.a_celsius * p_ratios[i];
            let pi_the =
                (INV_BOLTZMANN * RESISTOR_THEL_EA * (1.0 / 293.0 - 1.0 / (t_internal + 273.0)))
                    .exp();
            out.thermo_electrical += Fit(w * row.g_thel * pi_the);
        } else {
            out.humidity += Fit(w * row.g_rh * ph.rh_components);
        }
        out.thermal_cycling += Fit(w * row.g_tcy * ph.tcy_solder);
        out.mechanical += Fit(w * row.g_mech * ph.mech);
    }
    Ok(out)
}
