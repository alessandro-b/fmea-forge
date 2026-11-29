//! Fuses (FIDES 2009, SPEC-CALC §6.7; golden F1).
//!
//! ```text
//! bracket_i = 0.5 · ( Π_the,i + Π_TCy,i + Π_Mech,i + Π_RH,i + Π_Chi,i )
//! Π_the  = 0.13 · ((1/0.8)·I/I_rated)^1.5 · e^(11604·0.15·(1/293 − 1/(T+273)))  (op only)
//! Π_TCy  = 0.51 · TCY_SOLDER_i
//! Π_Mech = 0.06 · MECH_i
//! Π_RH   = 0.24 · RH_PECK(0.9)                                                   (non-op only)
//! Π_Chi  = 0.06 · Π_sal·Π_envir·Π_zone·Π_prot   ("Π_Area" = Π_zone, Guide naming)
//! ```
//! Reliability-prediction caveat (FIDES 2009): a fuse that opened has usually
//! performed its function — interpret this λ with care. The model excludes
//! the fuse holder (model it as a 2-contact component-support connector).

use model::component::FuseInputs;
use model::units::Fit;

use crate::context::ProfileContext;
use crate::contributions::StressBreakdown;
use crate::error::EngineError;
use crate::families::{check_ratio, resolve};
use crate::stress::INV_BOLTZMANN;

/// λ_0_Fuse = 0.5 for all fuse types (FIDES 2009).
pub const FUSE_LAMBDA0: f64 = 0.5;
/// C_sensitivity for fuses (FIDES 2009).
pub const FUSE_C_SENSITIVITY: f64 = 5.8;

pub fn contributions(
    reference: &str,
    ctx: &ProfileContext,
    placement: f64,
    inputs: &FuseInputs,
) -> Result<StressBreakdown, EngineError> {
    let i_ratios = resolve(reference, &inputs.current_ratio, ctx.phases.len())?;

    let mut out = StressBreakdown::default();
    for (i, ph) in ctx.phases.iter().enumerate() {
        let ind = ctx.pi_induced(i, placement, FUSE_C_SENSITIVITY);
        let w = ph.weight * FUSE_LAMBDA0 * ind;
        if ph.operating {
            check_ratio(reference, "current_ratio", i_ratios[i])?;
            let electrical = (i_ratios[i] / 0.8).powf(1.5);
            let thermal =
                (INV_BOLTZMANN * 0.15 * (1.0 / 293.0 - 1.0 / ph.ambient.guide_kelvin())).exp();
            out.thermo_electrical += Fit(w * 0.13 * electrical * thermal);
        } else {
            out.humidity += Fit(w * 0.24 * ph.rh_components);
        }
        out.thermal_cycling += Fit(w * 0.51 * ph.tcy_solder);
        out.mechanical += Fit(w * 0.06 * ph.mech);
        out.chemical += Fit(w * 0.06 * ph.chem_product);
    }
    Ok(out)
}
