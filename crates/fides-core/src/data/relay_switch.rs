//! Relay and switch technological-attribute tables
//! (FIDES 2009,
//! VERIFIED; matched against the reference dataset and goldens K1/SW1
//! plus the branch-test run K2/K3/SW2/SW3).

use model::component::{BreakingCapacity, ContactFinish, ContactProtection, LoadType};

/// λ_0_Relay = 1.1 (FIDES 2009).
pub const RELAY_LAMBDA0: f64 = 1.1;
/// λ_0_Switch = 0.85, all types (FIDES 2009).
pub const SWITCH_LAMBDA0: f64 = 0.85;
/// C_sensitivity (FIDES 2009).
pub const RELAY_C_SENSITIVITY: f64 = 7.55;
pub const SWITCH_C_SENSITIVITY: f64 = 7.45;
/// Guide default ΔT_relay for a continuously activated relay (FIDES 2009).
pub const RELAY_DEFAULT_RISE_C: f64 = 45.0;

/// π_pole = 1.25·N_DT + 0.5·N_ST + 0.5 (FIDES 2009; identical for
/// switches, FIDES 2009 — rotary/encoder types count all poles as DT,
/// which is the caller's input responsibility per the Guide note).
#[inline]
pub fn pi_pole(n_dt: u32, n_st: u32) -> f64 {
    1.25 * f64::from(n_dt) + 0.5 * f64::from(n_st) + 0.5
}

/// Contact-finish factors (π_ME_contact, π_RH_contact) — FIDES 2009.
pub fn contact_factors(finish: ContactFinish) -> (f64, f64) {
    match finish {
        ContactFinish::GoldPlated => (1.5, 1.0),
        ContactFinish::Silver => (1.0, 2.0),
    }
}

/// Relay breaking-capacity factors (π_TH_breaking, π_EL_breaking,
/// π_ME_breaking) — FIDES 2009.
pub fn relay_breaking_factors(b: BreakingCapacity) -> (f64, f64, f64) {
    match b {
        BreakingCapacity::Below2A => (1.8, 1.5, 3.0),
        BreakingCapacity::Above2A => (1.2, 1.2, 1.0),
    }
}

/// Switch breaking-capacity factors (π_EL_breaking, π_ME_breaking) —
/// FIDES 2009 (switches have no π_TH_breaking).
pub fn switch_breaking_factors(b: BreakingCapacity) -> (f64, f64) {
    match b {
        BreakingCapacity::Below2A => (1.5, 3.0),
        BreakingCapacity::Above2A => (1.2, 1.0),
    }
}

/// π_load_type (FIDES 2009). The S_V/S_I selections and the m₁/m₂ exponents are
/// applied by the family models.
pub fn pi_load(load: LoadType) -> f64 {
    match load {
        LoadType::Resistive => 0.3,
        LoadType::Inductive => 8.0,
        LoadType::IncandescentLamp => 4.0,
        LoadType::Capacitive => 6.0,
    }
}

/// S_V is the contact-voltage ratio for lamp and capacitive loads, 1
/// otherwise; S_I is the contact-current ratio except for capacitive loads
/// (FIDES 2009 table).
pub fn stress_selectors(load: LoadType, v_ratio: f64, i_ratio: f64) -> (f64, f64) {
    let sv = match load {
        LoadType::IncandescentLamp | LoadType::Capacitive => v_ratio,
        _ => 1.0,
    };
    let si = match load {
        LoadType::Capacitive => 1.0,
        _ => i_ratio,
    };
    (sv, si)
}

/// Exponents m₁/m₂: 3 for a ratio ≤ 1, else 8.8 (voltage) / 5.9 (current)
/// (FIDES 2009; the >1 branches validated by the branch-test run K3/SW3).
#[inline]
pub fn m1(v_ratio: f64) -> f64 {
    if v_ratio <= 1.0 {
        3.0
    } else {
        8.8
    }
}

#[inline]
pub fn m2(i_ratio: f64) -> f64 {
    if i_ratio <= 1.0 {
        3.0
    } else {
        5.9
    }
}

/// π_manoeuvres: 1 up to one manoeuvre per hour, √n above (FIDES 2009).
#[inline]
pub fn pi_manoeuvres(per_hour: f64) -> f64 {
    if per_hour <= 1.0 {
        1.0
    } else {
        per_hour.sqrt()
    }
}

/// Protection-level factors (π_prot_CHI, π_prot_TCY) — FIDES 2009.
pub fn protection_factors(p: ContactProtection) -> (f64, f64) {
    match p {
        ContactProtection::Hermetic => (0.01, 1.0),
        ContactProtection::Sealed => (0.6, 3.0),
        ContactProtection::NotSealed => (1.0, 3.0),
    }
}

/// Relay/switch T′ for the operating thermal factor (FIDES 2009,
/// FIDES 2009).
///
/// Cold branch (t_eff ≤ 0 °C): T′ = 40 − t_eff, the reading measurably
/// implemented by the reference tool and chosen by arbitration
/// (docs/discrepancies/004). The Guide as printed reads
/// `T′ = 40 − (85/55)·t_eff`, documented here for the record:
pub const _TPRIME_COLD_SLOPE_AS_PRINTED: f64 = 85.0 / 55.0; // not used — see 004
#[inline]
pub fn t_prime(t_eff_celsius: f64) -> f64 {
    if t_eff_celsius <= 0.0 {
        40.0 - t_eff_celsius
    } else if t_eff_celsius <= 40.0 {
        40.0
    } else {
        t_eff_celsius
    }
}

/// Switch-type C coefficients (C_TH, C_TCy, C_ME, C_RH, C_EL) —
/// FIDES 2009 table, keyed by the catalogue type code.
pub fn switch_type_coefficients(code: &str) -> Option<(f64, f64, f64, f64, f64)> {
    Some(match code {
        // Limit switch / microcontacts and momentary push button: all 1.
        "ECSW_48" | "ECSW_55" => (1.0, 1.0, 1.0, 1.0, 1.0),
        // Toggle, reference notes, lever, DIP, permanent (bistable) push button.
        "ECSW_49" | "ECSW_50" | "ECSW_51" | "ECSW_52" | "ECSW_56" => (1.11, 0.56, 1.11, 0.56, 0.56),
        // Rotary and encoder wheel.
        "ECSW_53" | "ECSW_54" => (1.78, 1.19, 1.78, 1.19, 1.19),
        _ => return None,
    })
}
