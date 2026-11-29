//! Capacitors: ceramic / aluminium / tantalum share one model shape
//! (FIDES 2009 §6.8, FIDES 2009 §6.9, FIDES 2009 §6.10; goldens
//! C1..C89, CT1, CT2).
//!
//! ```text
//! bracket_i = λ_0 · ( γ_TH-EL · Π_the,i + γ_TCy · TCY_SOLDER_i + γ_Mech · MECH_i )
//! Π_the = ((1/S_ref) · V_applied/V_rated)³ · ARR(Ea, T_board)   (op only)
//! ```
//! No humidity term for any capacitor family. Aluminium and tantalum carry
//! the Guide's limited-life warning (reported by the engine, not a factor).

use model::component::CapacitorInputs;
use model::units::Fit;

use crate::context::ProfileContext;
use crate::contributions::StressBreakdown;
use crate::data::capacitor::CapacitorRow;
use crate::error::EngineError;
use crate::families::{check_ratio, resolve};
use crate::stress::arrhenius;

/// Shared computation, parameterised by the family's data row lookup.
pub fn contributions(
    reference: &str,
    ctx: &ProfileContext,
    placement: f64,
    inputs: &CapacitorInputs,
    row: Option<&'static CapacitorRow>,
    family_label: &'static str,
) -> Result<StressBreakdown, EngineError> {
    let row = row.ok_or_else(|| EngineError::UnknownSubtype {
        reference: reference.to_string(),
        family: family_label,
        code: inputs.subtype.0.clone(),
    })?;
    let v_ratios = resolve(reference, &inputs.voltage_ratio, ctx.phases.len())?;

    let mut out = StressBreakdown::default();
    for (i, ph) in ctx.phases.iter().enumerate() {
        let ind = ctx.pi_induced(i, placement, row.c_sensitivity);
        let w = ph.weight * row.lambda0 * ind;
        if ph.operating {
            check_ratio(reference, "voltage_ratio", v_ratios[i])?;
            // ((1/S_ref)·V/V_rated)³ · ARR(Ea, T) — FIDES 2009 and the
            // identical aluminium/tantalum forms (FIDES 2009).
            let electrical = (v_ratios[i] / row.s_ref).powi(3);
            out.thermo_electrical +=
                Fit(w * row.g_thel * electrical * arrhenius(row.ea, ph.ambient));
        }
        out.thermal_cycling += Fit(w * row.g_tcy * ph.tcy_solder);
        out.mechanical += Fit(w * row.g_mech * ph.mech);
    }
    Ok(out)
}
