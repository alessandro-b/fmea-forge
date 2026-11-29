//! Switches (FIDES 2009, SPEC-CALC §6.14; goldens SW1 +
//! branch-test SW2/SW3). Limited-life family.
//!
//! Relay-shaped model with the per-type C coefficients (FIDES 2009), leading
//! coefficients 0.21/0.59/0.02/0.06/0.12, T′ on T_amb directly (no ΔT_relay),
//! no π_TH_breaking and no U_nominal/U_coil term; π_pole enters the TCy term
//! (FIDES 2009). Rotary/encoder poles must be entered as DT (Guide note,
//! caller responsibility).

use model::component::SwitchInputs;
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
    inputs: &SwitchInputs,
) -> Result<StressBreakdown, EngineError> {
    let (c_th, c_tcy, c_me, c_rh, c_el) = rs::switch_type_coefficients(&inputs.switch_type.0 .0)
        .ok_or_else(|| EngineError::UnknownSubtype {
            reference: reference.to_string(),
            family: "switch type",
            code: inputs.switch_type.0 .0.clone(),
        })?;
    let (pi_me_contact, pi_rh_contact) = rs::contact_factors(inputs.contact);
    let (pi_el_brk, pi_me_brk) = rs::switch_breaking_factors(inputs.breaking);
    let pi_load = rs::pi_load(inputs.load);
    let (pi_prot_chi, pi_prot_tcy) = rs::protection_factors(inputs.protection);
    let pi_pole = rs::pi_pole(inputs.poles_dt, inputs.poles_st);

    let v_ratios = resolve(reference, &inputs.voltage_ratio, ctx.phases.len())?;
    let i_ratios = resolve(reference, &inputs.current_ratio, ctx.phases.len())?;
    let manoeuvres = resolve(reference, &inputs.manoeuvres_per_hour, ctx.phases.len())?;

    let mut out = StressBreakdown::default();
    for (i, ph) in ctx.phases.iter().enumerate() {
        let ind = ctx.pi_induced(i, placement, rs::SWITCH_C_SENSITIVITY);
        let w = ph.weight * rs::SWITCH_LAMBDA0 * ind;
        let pi_chem = ph.chem_product * pi_prot_chi;
        check_ratio(reference, "manoeuvres_per_hour", manoeuvres[i])?;
        let pi_man = rs::pi_manoeuvres(manoeuvres[i]);

        if ph.operating {
            check_ratio(reference, "voltage_ratio", v_ratios[i])?;
            check_ratio(reference, "current_ratio", i_ratios[i])?;
            // T′ on the ambient temperature directly (FIDES 2009); cold
            // branch per docs/discrepancies/004 (validated by SW2/SW3).
            let t_amb = ph.ambient.value();
            let pi_th_contact = if t_amb <= 125.0 {
                1.0
            } else {
                pi_me_contact * pi_pole
            };
            let t_prime = rs::t_prime(t_amb);
            out.thermal += Fit(w
                * 0.21
                * c_th
                * (1.0 + pi_chem)
                * pi_man
                * pi_th_contact
                * (INV_BOLTZMANN * 0.25 * (1.0 / 313.0 - 1.0 / (273.0 + t_prime))).exp());
            let (sv, si) = rs::stress_selectors(inputs.load, v_ratios[i], i_ratios[i]);
            out.electrical += Fit(w
                * 0.59
                * c_el
                * pi_pole
                * pi_el_brk
                * pi_load
                * pi_man
                * sv.powf(rs::m1(v_ratios[i]))
                * si.powf(rs::m2(i_ratios[i])));
        }
        // π_pole enters the switch TCy term (unlike relays, FIDES 2009).
        out.thermal_cycling += Fit(w * 0.02 * c_tcy * pi_pole * pi_prot_tcy * ph.tcy_solder);
        out.mechanical += Fit(w
            * 0.06
            * c_me
            * (1.0 + pi_chem)
            * pi_pole
            * pi_me_contact
            * pi_man
            * pi_me_brk
            * ph.mech);
        // ALL phases — discrepancy 001.
        out.humidity += Fit(w * 0.12 * c_rh * pi_pole * pi_chem * pi_rh_contact * ph.rh_components);
    }
    Ok(out)
}
