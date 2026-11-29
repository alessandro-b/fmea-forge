//! Monostable electromechanical relays (FIDES 2009,
//! SPEC-CALC §6.13; goldens K1 + branch-test K2/K3). Limited-life family.
//!
//! ```text
//! Π_chemical = π_sal·π_zone·π_envir·π_prot·π_prot_CHI
//! Π_Thermal  = 0.29·(1+Π_chem)·π_man·π_TH_contact·π_TH_breaking
//!              · e^(11604·0.25·(1/313 − 1/(273+T')))              (op only)
//! Π_Electr.  = 0.55·π_pole·π_EL_breaking·π_load·π_man
//!              · S_V^m1 · S_I^m2 · (U_nominal/U_coil)             (op only)
//! Π_TCy      = 0.02·π_prot_TCY·TCY_SOLDER_i
//! Π_Mech     = 0.05·(1+Π_chem)·π_pole·π_ME_contact·π_man·π_ME_breaking·MECH_i
//! Π_RH       = 0.09·π_pole·Π_chem·π_RH_contact·RH_PECK(0.9)      (ALL phases, disc. 001)
//! ```
//! T′ uses t_eff = T_amb + ΔT_relay; the cold branch is 40 − t_eff per the
//! user-arbitrated the reference implementation reading (docs/discrepancies/004).

use model::component::RelayInputs;
use model::units::Fit;

use crate::context::ProfileContext;
use crate::contributions::StressBreakdown;
use crate::data::relay_switch as rs;
use crate::error::EngineError;
use crate::families::{check_ratio, resolve};
use crate::stress::INV_BOLTZMANN;

pub fn contributions(
    reference: &str,
    ctx: &ProfileContext,
    placement: f64,
    inputs: &RelayInputs,
) -> Result<StressBreakdown, EngineError> {
    let (pi_me_contact, pi_rh_contact) = rs::contact_factors(inputs.contact);
    let (pi_th_brk, pi_el_brk, pi_me_brk) = rs::relay_breaking_factors(inputs.breaking);
    let pi_load = rs::pi_load(inputs.load);
    let (pi_prot_chi, pi_prot_tcy) = rs::protection_factors(inputs.protection);
    let pi_pole = rs::pi_pole(inputs.poles_dt, inputs.poles_st);

    let rises = resolve(reference, &inputs.relay_rise, ctx.phases.len())?;
    let v_ratios = resolve(reference, &inputs.voltage_ratio, ctx.phases.len())?;
    let i_ratios = resolve(reference, &inputs.current_ratio, ctx.phases.len())?;
    let u_ratios = resolve(reference, &inputs.coil_voltage_ratio, ctx.phases.len())?;
    let manoeuvres = resolve(reference, &inputs.manoeuvres_per_hour, ctx.phases.len())?;

    let mut out = StressBreakdown::default();
    for (i, ph) in ctx.phases.iter().enumerate() {
        let ind = ctx.pi_induced(i, placement, rs::RELAY_C_SENSITIVITY);
        let w = ph.weight * rs::RELAY_LAMBDA0 * ind;
        // Π_chemical multiplies the phase pollution product by the relay
        // protection factor (FIDES 2009).
        let pi_chem = ph.chem_product * pi_prot_chi;
        check_ratio(reference, "manoeuvres_per_hour", manoeuvres[i])?;
        let pi_man = rs::pi_manoeuvres(manoeuvres[i]);

        if ph.operating {
            check_ratio(reference, "voltage_ratio", v_ratios[i])?;
            check_ratio(reference, "current_ratio", i_ratios[i])?;
            check_ratio(reference, "coil_voltage_ratio", u_ratios[i])?;
            // t_eff = T_amb + ΔT_relay; contact aggravation above 125 °C.
            let t_eff = ph.ambient.value() + rises[i].value();
            let pi_th_contact = if t_eff <= 125.0 {
                1.0
            } else {
                pi_me_contact * pi_pole
            };
            let t_prime = rs::t_prime(t_eff);
            out.thermal += Fit(w
                * 0.29
                * (1.0 + pi_chem)
                * pi_man
                * pi_th_contact
                * pi_th_brk
                * (INV_BOLTZMANN * 0.25 * (1.0 / 313.0 - 1.0 / (273.0 + t_prime))).exp());
            // Electrical stress with load-dependent S_V/S_I and their m
            // exponents; the >1 branches (8.8 / 5.9) validated by K3.
            let (sv, si) = rs::stress_selectors(inputs.load, v_ratios[i], i_ratios[i]);
            out.electrical += Fit(w
                * 0.55
                * pi_pole
                * pi_el_brk
                * pi_load
                * pi_man
                * sv.powf(rs::m1(v_ratios[i]))
                * si.powf(rs::m2(i_ratios[i]))
                * u_ratios[i]);
        }
        out.thermal_cycling += Fit(w * 0.02 * pi_prot_tcy * ph.tcy_solder);
        out.mechanical += Fit(w
            * 0.05
            * (1.0 + pi_chem)
            * pi_pole
            * pi_me_contact
            * pi_man
            * pi_me_brk
            * ph.mech);
        // ALL phases — discrepancy 001 (relays have no suppression note).
        out.humidity += Fit(w * 0.09 * pi_pole * pi_chem * pi_rh_contact * ph.rh_components);
    }
    Ok(out)
}
