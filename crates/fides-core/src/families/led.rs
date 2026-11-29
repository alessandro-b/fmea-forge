//! LED (FIDES 2009, SPEC-CALC §6.4; goldens LED1/LED2).
//!
//! Discrete-style five-term structure; the thermal activation coefficient is
//! **0.4** (FIDES 2009), not the 0.7 of ICs/discretes. Limited-life family.

use model::component::LedInputs;
use model::units::Fit;

use crate::context::ProfileContext;
use crate::contributions::StressBreakdown;
use crate::data::led::{led_case, led_chip, LED_C_SENSITIVITY, LED_THERMAL_EA};
use crate::error::EngineError;
use crate::families::resolve;
use crate::stress::arrhenius;

pub fn contributions(
    reference: &str,
    ctx: &ProfileContext,
    placement: f64,
    inputs: &LedInputs,
) -> Result<StressBreakdown, EngineError> {
    let case = led_case(&inputs.case.0).ok_or_else(|| EngineError::UnknownSubtype {
        reference: reference.to_string(),
        family: "LED case",
        code: inputs.case.0.clone(),
    })?;
    let lam_th_single = led_chip(&inputs.chip.0).ok_or_else(|| EngineError::UnknownSubtype {
        reference: reference.to_string(),
        family: "LED chip",
        code: inputs.chip.0.clone(),
    })?;
    if inputs.elements_in_case == 0 {
        return Err(EngineError::BadComponentCount {
            reference: reference.to_string(),
            what: "elements_in_case",
            value: inputs.elements_in_case,
        });
    }
    // N diodes in one case: λ_0TH × √N (FIDES 2009; a 3-colour white LED
    // uses the white row directly, caller's responsibility per the note).
    let lam_th = lam_th_single * f64::from(inputs.elements_in_case).sqrt();
    let rises = resolve(reference, &inputs.junction_rise, ctx.phases.len())?;

    let mut out = StressBreakdown::default();
    for (i, ph) in ctx.phases.iter().enumerate() {
        let ind = ctx.pi_induced(i, placement, LED_C_SENSITIVITY);
        let w = ph.weight * ind;
        if ph.operating {
            // Π_Thermal = ARR(0.4, T_J) — LED-specific coefficient (FIDES 2009).
            let t_j = ph.ambient.plus(rises[i]);
            out.thermal += Fit(w * lam_th * arrhenius(LED_THERMAL_EA, t_j));
        } else {
            out.humidity += Fit(w * case.rh * ph.rh_components);
        }
        out.thermal_cycling +=
            Fit(w * (case.tcy_case * ph.tcy_case + case.tcy_solder * ph.tcy_solder));
        out.mechanical += Fit(w * case.mech * ph.mech);
    }
    Ok(out)
}
