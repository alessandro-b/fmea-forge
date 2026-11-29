//! Magnetic components (FIDES 2009, SPEC-CALC §6.11;
//! goldens FL1/L1).
//!
//! ```text
//! bracket_i = λ_0 · ( γ_TH-EL · ARR(0.15, T + ΔT)   (op only)
//!                   + γ_TCy · TCY_SOLDER_i + γ_Mech · MECH_i )
//! ```
//! ΔT: the BOM-provided rise overrides the Guide's typical-value table,
//! which is only a fallback "if a better estimate is not available"
//! (FIDES 2009; SPEC-CALC §9, interpretation 4 — settled empirically).

use model::component::MagneticInputs;
use model::units::Fit;

use crate::context::ProfileContext;
use crate::contributions::StressBreakdown;
use crate::data::magnetic::{magnetic as magnetic_row, MAGNETIC_EA};
use crate::error::EngineError;
use crate::families::resolve;
use crate::stress::arrhenius;

pub fn contributions(
    reference: &str,
    ctx: &ProfileContext,
    placement: f64,
    inputs: &MagneticInputs,
) -> Result<StressBreakdown, EngineError> {
    let row = magnetic_row(&inputs.subtype.0).ok_or_else(|| EngineError::UnknownSubtype {
        reference: reference.to_string(),
        family: "magnetic",
        code: inputs.subtype.0.clone(),
    })?;
    let rises = resolve(reference, &inputs.temperature_rise, ctx.phases.len())?;

    let mut out = StressBreakdown::default();
    for (i, ph) in ctx.phases.iter().enumerate() {
        let ind = ctx.pi_induced(i, placement, row.c_sensitivity);
        let w = ph.weight * row.lambda0 * ind;
        if ph.operating {
            // BOM rise wins; the table's typical ΔT is the fallback (FIDES 2009).
            let dt = rises[i].unwrap_or(row.typical_rise);
            out.thermo_electrical +=
                Fit(w * row.g_thel * arrhenius(MAGNETIC_EA, ph.ambient.plus(dt)));
        }
        out.thermal_cycling += Fit(w * row.g_tcy * ph.tcy_solder);
        out.mechanical += Fit(w * row.g_mech * ph.mech);
    }
    Ok(out)
}
