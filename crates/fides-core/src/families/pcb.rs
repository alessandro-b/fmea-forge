//! Printed circuit board (FIDES 2009, SPEC-CALC §6.15;
//! golden PCB).
//!
//! ```text
//! λ_0PCB = 5·10⁻⁴ · √N_layers · (N_connection/2) · Π_Class · Π_Techno-PCB
//! bracket_i = λ_0PCB · ( 0.6·Π_TV·TCY_SOLDER_i + 0.2·Π_TV·MECH_i
//!                      + 0.18·Π_TV·RH_PECK(0.8)              ← ALL phases
//!                      + 0.02·Π_TV·Π_sal·Π_envir·Π_zone·Π_prot )
//! Π_TV = 1 below 110 °C, e^(0.2·(T − 110)) above.
//! ```
//! The humidity term applies in operating phases too — literal Guide
//! reading confirmed at machine precision (docs/discrepancies/001).
//! Π_placement is fixed at 1 for PCBs (FIDES 2009); the engine enforces it.

use model::component::PcbInputs;
use model::units::Fit;

use crate::context::ProfileContext;
use crate::contributions::StressBreakdown;
use crate::data::pcb::{pi_class, pi_techno, PCB_C_SENSITIVITY};
use crate::error::EngineError;

pub fn contributions(
    reference: &str,
    ctx: &ProfileContext,
    inputs: &PcbInputs,
) -> Result<StressBreakdown, EngineError> {
    if inputs.layers == 0 {
        return Err(EngineError::BadComponentCount {
            reference: reference.to_string(),
            what: "layers",
            value: inputs.layers,
        });
    }
    if inputs.connections == 0 {
        return Err(EngineError::BadComponentCount {
            reference: reference.to_string(),
            what: "connections",
            value: inputs.connections,
        });
    }
    // λ_0PCB (FIDES 2009).
    let lambda0 = 5e-4
        * f64::from(inputs.layers).sqrt()
        * (f64::from(inputs.connections) / 2.0)
        * pi_class(inputs.class)
        * pi_techno(inputs.technology);

    let mut out = StressBreakdown::default();
    for (i, ph) in ctx.phases.iter().enumerate() {
        // Π_placement = 1 for PCBs (FIDES 2009).
        let ind = ctx.pi_induced(i, 1.0, PCB_C_SENSITIVITY);
        // Π_TV thermal aggravation above 110 °C board temperature (FIDES 2009).
        let t = ph.ambient.value();
        let pi_tv = if t < 110.0 {
            1.0
        } else {
            (0.2 * (t - 110.0)).exp()
        };
        let w = ph.weight * lambda0 * pi_tv * ind;
        out.thermal_cycling += Fit(w * 0.6 * ph.tcy_solder);
        out.mechanical += Fit(w * 0.2 * ph.mech);
        // ALL phases — discrepancy 001 (no operating suppression printed).
        out.humidity += Fit(w * 0.18 * ph.rh_board);
        out.chemical += Fit(w * 0.02 * ph.chem_product);
    }
    Ok(out)
}
