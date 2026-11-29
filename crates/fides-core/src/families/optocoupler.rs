//! Optocouplers (FIDES 2009, SPEC-CALC §6.5;
//! golden OK1).
//!
//! ```text
//! bracket_i =   λ_0TH·√N · Π_Thermal,i                       (op only)
//!             + λ_0TCy_Case · TCY_CASE_i
//!             + (λ_0TCy_Solder + λ_0TCy_Chip·√N) · TCY_SOLDER_i
//!             + λ_0RH · Π_RH,i                                (non-op only)
//!             + (λ_0Case_Mech + λ_0Chip_Mech·√N) · MECH_i
//! ```
//! The chip adds its own λ₀ to the solder-joint cycling and mechanical
//! terms (FIDES 2009). Thermal coefficient 0.4 per the chip table — the
//! printed 0.7 is a Guide typo (docs/discrepancies/003).

use model::component::OptoInputs;
use model::units::Fit;

use crate::context::ProfileContext;
use crate::contributions::StressBreakdown;
use crate::data::discrete::ds_case;
use crate::data::opto::{opto_case_to_ds, opto_chip, OPTO_C_SENSITIVITY, OPTO_THERMAL_EA};
use crate::error::EngineError;
use crate::families::resolve;
use crate::stress::arrhenius;

pub fn contributions(
    reference: &str,
    ctx: &ProfileContext,
    placement: f64,
    inputs: &OptoInputs,
) -> Result<StressBreakdown, EngineError> {
    let (lam_th_single, lam_tcy_chip_single, lam_mech_chip_single) = opto_chip(&inputs.chip.0)
        .ok_or_else(|| EngineError::UnknownSubtype {
            reference: reference.to_string(),
            family: "optocoupler chip",
            code: inputs.chip.0.clone(),
        })?;
    // Case codes ECOP_03..11 map onto the discrete case table (FIDES 2009 note).
    // Two lookups, one typed error: an unknown ECOP case code and a mapping
    // target missing from the discrete table report identically.
    let case = opto_case_to_ds(&inputs.case.0)
        .and_then(ds_case)
        .ok_or_else(|| EngineError::UnknownSubtype {
            reference: reference.to_string(),
            family: "optocoupler case",
            code: inputs.case.0.clone(),
        })?;
    if inputs.elements_in_case == 0 {
        return Err(EngineError::BadComponentCount {
            reference: reference.to_string(),
            what: "elements_in_case",
            value: inputs.elements_in_case,
        });
    }
    // N optocouplers in one case: the three chip λ₀ values × √N (FIDES 2009).
    let n = f64::from(inputs.elements_in_case).sqrt();
    let lam_th = lam_th_single * n;
    let lam_tcy_chip = lam_tcy_chip_single * n;
    let lam_mech_chip = lam_mech_chip_single * n;

    let rises = resolve(reference, &inputs.junction_rise, ctx.phases.len())?;

    let mut out = StressBreakdown::default();
    for (i, ph) in ctx.phases.iter().enumerate() {
        let ind = ctx.pi_induced(i, placement, OPTO_C_SENSITIVITY);
        let w = ph.weight * ind;
        if ph.operating {
            let t_j = ph.ambient.plus(rises[i]);
            out.thermal += Fit(w * lam_th * arrhenius(OPTO_THERMAL_EA, t_j));
        } else {
            out.humidity += Fit(w * case.rh * ph.rh_components);
        }
        out.thermal_cycling +=
            Fit(w
                * (case.tcy_case * ph.tcy_case + (case.tcy_solder + lam_tcy_chip) * ph.tcy_solder));
        out.mechanical += Fit(w * (case.mech + lam_mech_chip) * ph.mech);
    }
    Ok(out)
}
