//! ASIC (FIDES 2009, SPEC-CALC §6.2; golden GA1).
//!
//! `λ_ASIC = λ_Physical × Π_Process_ASIC × Π_PM × Π_Process` (FIDES 2009):
//! the IC physical model verbatim, the ASIC chip λ_0TH table (FIDES 2009), and
//! the extra Π_Process_ASIC multiplier (applied here on the physical term —
//! algebraically identical since the model is a plain product).

use model::component::AsicInputs;

use crate::context::ProfileContext;
use crate::contributions::StressBreakdown;
use crate::data::ic_cases::ic_case;
use crate::data::ic_chips::asic_chip;
use crate::error::EngineError;
use crate::families::integrated_circuit::{case_lambda0s, ic_structure};
use crate::families::resolve;
use crate::process::validate_pi_process_asic;

pub fn contributions(
    reference: &str,
    ctx: &ProfileContext,
    placement: f64,
    inputs: &AsicInputs,
) -> Result<StressBreakdown, EngineError> {
    let case = ic_case(&inputs.case.0).ok_or_else(|| EngineError::UnknownSubtype {
        reference: reference.to_string(),
        family: "ASIC case (IC catalogue)",
        code: inputs.case.0.clone(),
    })?;
    let lam_th = asic_chip(&inputs.chip.0).ok_or_else(|| EngineError::UnknownSubtype {
        reference: reference.to_string(),
        family: "ASIC chip",
        code: inputs.chip.0.clone(),
    })?;
    let lam0s = case_lambda0s(reference, case, inputs.pins)?;
    let rises = resolve(reference, &inputs.junction_rise, ctx.phases.len())?;
    // Π_Process_ASIC ∈ [1, 4], default 2.5 (FIDES 2009).
    let pa = validate_pi_process_asic(inputs.pi_process_asic)?;
    Ok(ic_structure(ctx, placement, lam_th, lam0s, &rises, pa))
}
