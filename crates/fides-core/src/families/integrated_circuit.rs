//! Integrated circuits (FIDES 2009,
//! SPEC-CALC §6.1; validated by goldens U1/U3/U5/U6/U10/U11).
//!
//! ```text
//! bracket_i =   λ_0TH · Π_Thermal,i                (Π_Thermal = ARR(0.7, T_J), op only)
//!             + λ_0TCy_Case · TCY_CASE_i
//!             + λ_0TCy_Solder · TCY_SOLDER_i
//!             + λ_0RH · Π_RH,i                     (non-op only; 0 for hermetic cases)
//!             + λ_0Mech · MECH_i
//! λ_0,stress = e^(−a) · Np^b (per-case a/b table, FIDES 2009)
//! ```

use model::component::IcInputs;
use model::units::Fit;

use crate::context::ProfileContext;
use crate::contributions::StressBreakdown;
use crate::data::ic_cases::{ic_case, IcCase};
use crate::data::ic_chips::{ic_chip, IC_C_SENSITIVITY};
use crate::error::EngineError;
use crate::families::resolve;
use crate::stress::arrhenius;

/// Thermal activation coefficient for ICs (FIDES 2009).
pub const IC_THERMAL_EA: f64 = 0.7;

/// λ_0_Stress = e^(−a) · Np^b (FIDES 2009).
#[inline]
fn lambda0(ab: (f64, f64), np: f64) -> f64 {
    (-ab.0).exp() * np.powf(ab.1)
}

/// Case λ₀ set resolved for a pin count, with the Np validity check
/// (typed error outside the case's catalogue range, brief §4.2).
pub(crate) fn case_lambda0s(
    reference: &str,
    case: &IcCase,
    pins: u32,
) -> Result<(f64, f64, f64, f64), EngineError> {
    if pins < case.np_min || pins > case.np_max {
        return Err(EngineError::PinsOutOfRange {
            reference: reference.to_string(),
            code: case.code.to_string(),
            pins,
            min: case.np_min,
            max: case.np_max,
        });
    }
    let np = f64::from(pins);
    // Hermetic cases: humidity failure rate is null (λ_0RH = 0, FIDES 2009 note).
    let rh = case.rh.map(|ab| lambda0(ab, np)).unwrap_or(0.0);
    Ok((
        rh,
        lambda0(case.tcy_case, np),
        lambda0(case.tcy_solder, np),
        lambda0(case.mech, np),
    ))
}

/// Shared IC-structure computation, reused verbatim by the ASIC model
/// (FIDES 2009: "ASICs are modelled in the same way as other integrated
/// circuits"). `lam_th` is the chip λ_0TH; `extra` multiplies every term
/// (1.0 for ICs, Π_Process_ASIC for ASICs).
pub(crate) fn ic_structure(
    ctx: &ProfileContext,
    placement: f64,
    lam_th: f64,
    lam0s: (f64, f64, f64, f64),
    rises: &[model::units::DeltaT],
    extra: f64,
) -> StressBreakdown {
    let (lam_rh, lam_tcy_case, lam_tcy_solder, lam_mech) = lam0s;
    let mut out = StressBreakdown::default();
    for (i, ph) in ctx.phases.iter().enumerate() {
        // Π_induced for this phase (SPEC-CALC §4).
        let ind = ctx.pi_induced(i, placement, IC_C_SENSITIVITY);
        let w = ph.weight * ind * extra;
        if ph.operating {
            // T_J = T_ambient + rise (FIDES 2009); thermal is op-only.
            let t_j = ph.ambient.plus(rises[i]);
            out.thermal += Fit(w * lam_th * arrhenius(IC_THERMAL_EA, t_j));
        } else {
            // Humidity applies in non-operating phases only (FIDES 2009).
            out.humidity += Fit(w * lam_rh * ph.rh_components);
        }
        // Case + solder-joint cycling are reported as one bucket (golden
        // "BY STRESS" convention, SPEC-CALC §1).
        out.thermal_cycling +=
            Fit(w * (lam_tcy_case * ph.tcy_case + lam_tcy_solder * ph.tcy_solder));
        out.mechanical += Fit(w * lam_mech * ph.mech);
    }
    out
}

pub fn contributions(
    reference: &str,
    ctx: &ProfileContext,
    placement: f64,
    inputs: &IcInputs,
) -> Result<StressBreakdown, EngineError> {
    let case = ic_case(&inputs.case.0).ok_or_else(|| EngineError::UnknownSubtype {
        reference: reference.to_string(),
        family: "integrated circuit case",
        code: inputs.case.0.clone(),
    })?;
    let lam_th = ic_chip(&inputs.chip.0).ok_or_else(|| EngineError::UnknownSubtype {
        reference: reference.to_string(),
        family: "integrated circuit chip",
        code: inputs.chip.0.clone(),
    })?;
    let lam0s = case_lambda0s(reference, case, inputs.pins)?;
    let rises = resolve(reference, &inputs.junction_rise, ctx.phases.len())?;
    Ok(ic_structure(ctx, placement, lam_th, lam0s, &rises, 1.0))
}
