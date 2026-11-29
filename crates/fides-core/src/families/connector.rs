//! Connectors (FIDES 2009, SPEC-CALC §6.16; goldens
//! CN1..CN3). Half-connector-pair model.
//!
//! ```text
//! λ_0 = λ_type · Π_connection · √N_contact · Π_cycle
//! bracket_i = λ_0 · ( 0.58 · e^(11604·0.1·(1/293 − 1/(T + ΔT_insert + 273)))  (op only)
//!                   + 0.04·TCY_SOLDER_i + 0.05·MECH_i
//!                   + 0.13·RH_PECK(0.8)                                        ← ALL phases
//!                   + 0.20·Π_sal·Π_envir·Π_zone·Π_prot )
//! ```
//! Humidity in ALL phases per the literal Guide reading, machine-precision
//! confirmed (docs/discrepancies/001). Π_placement fixed at 1 (FIDES 2009).

use model::component::ConnectorInputs;
use model::units::Fit;

use crate::context::ProfileContext;
use crate::contributions::StressBreakdown;
use crate::data::connector::{lambda_type, pi_connection, pi_cycle, CONNECTOR_C_SENSITIVITY};
use crate::error::EngineError;
use crate::families::{check_ratio, resolve};
use crate::stress::INV_BOLTZMANN;

pub fn contributions(
    reference: &str,
    ctx: &ProfileContext,
    inputs: &ConnectorInputs,
) -> Result<StressBreakdown, EngineError> {
    if inputs.contacts == 0 {
        return Err(EngineError::BadComponentCount {
            reference: reference.to_string(),
            what: "contacts",
            value: inputs.contacts,
        });
    }
    check_ratio(
        reference,
        "mating_cycles_per_year",
        inputs.mating_cycles_per_year,
    )?;
    // λ_0_Connector chain (FIDES 2009).
    let lambda0 = lambda_type(inputs.connector_type)
        * pi_connection(inputs.connection)
        * f64::from(inputs.contacts).sqrt()
        * pi_cycle(inputs.mating_cycles_per_year);

    let rises = resolve(reference, &inputs.insert_rise, ctx.phases.len())?;

    let mut out = StressBreakdown::default();
    for (i, ph) in ctx.phases.iter().enumerate() {
        // Π_placement = 1 for connectors (FIDES 2009).
        let ind = ctx.pi_induced(i, 1.0, CONNECTOR_C_SENSITIVITY);
        let w = ph.weight * lambda0 * ind;
        if ph.operating {
            // Thermal with the insert temperature rise, Ea coefficient 0.1
            // (FIDES 2009).
            let t = ph.ambient.plus(rises[i]);
            out.thermal += Fit(w
                * 0.58
                * (INV_BOLTZMANN * 0.1 * (1.0 / 293.0 - 1.0 / t.guide_kelvin())).exp());
        }
        out.thermal_cycling += Fit(w * 0.04 * ph.tcy_solder);
        out.mechanical += Fit(w * 0.05 * ph.mech);
        // ALL phases — discrepancy 001; note the 0.8 Peck coefficient.
        out.humidity += Fit(w * 0.13 * ph.rh_board);
        out.chemical += Fit(w * 0.20 * ph.chem_product);
    }
    Ok(out)
}
