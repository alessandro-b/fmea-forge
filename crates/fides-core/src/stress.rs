//! The five common stress acceleration building blocks (SPEC-CALC §5).
//!
//! Every family sheet composes its Π_stress factors from these forms; the
//! per-family γ/λ₀ weighting happens in `families/*`. All temperatures use
//! the Guide's `T + 273` Kelvin convention ([`model::units::Celsius::guide_kelvin`]).
//!
//! Constants used verbatim as the Guide prints them (SPEC-CALC §0):
//! `11604` ≈ 1/K_B in K/eV (FIDES 2009),
//! `1414` = 0.122 eV / K_B (FIDES 2009).

use model::units::{Celsius, DeltaT, Grms, Hours, RelativeHumidity};

/// 1/K_B in K/eV as printed by the FIDES 2009 Guide.
pub const INV_BOLTZMANN: f64 = 11604.0;
/// 0.122 eV / K_B as printed by the FIDES 2009 Guide.
pub const TCY_ACTIVATION: f64 = 1414.0;

/// Arrhenius acceleration referenced to 20 °C (293 K):
/// `ARR(Ea, T) = e^(11604 · Ea · (1/293 − 1/(T + 273)))`
/// (FIDES 2009; used with family-specific Ea,
/// e.g. FIDES 2009 thermal, FIDES 2009 thermo-electrical).
#[inline]
pub fn arrhenius(ea_ev: f64, t: Celsius) -> f64 {
    (INV_BOLTZMANN * ea_ev * (1.0 / 293.0 - 1.0 / t.guide_kelvin())).exp()
}

/// Norris-Landzberg thermal-cycling term, solder-joint form (exponent 1.9,
/// cycle-duration factor min(θ,2)/2 to the 1/3 power):
/// `(12·N/t) · (min(θ_cy,2)/2)^(1/3) · (ΔT/20)^1.9 · e^(1414·(1/313 − 1/(T_max+273)))`
/// (FIDES 2009 Π_TCy_SolderJoints; the
/// same form carries the γ_TCy weights of the passive families, e.g.
/// FIDES 2009).
#[inline]
pub fn tcy_solder(
    cycles_per_year: f64,
    t_annual: Hours,
    theta: Hours,
    dt: DeltaT,
    t_max: Celsius,
) -> f64 {
    (12.0 * cycles_per_year / t_annual.value())
        * (theta.value().min(2.0) / 2.0).powf(1.0 / 3.0)
        * (dt.value() / 20.0).powf(1.9)
        * (TCY_ACTIVATION * (1.0 / 313.0 - 1.0 / t_max.guide_kelvin())).exp()
}

/// Norris-Landzberg thermal-cycling term, case form (exponent 4, no cycle
/// duration factor): `(12·N/t) · (ΔT/20)^4 · e^(1414·(1/313 − 1/(T_max+273)))`
/// (FIDES 2009 Π_TCy_Case).
#[inline]
pub fn tcy_case(cycles_per_year: f64, t_annual: Hours, dt: DeltaT, t_max: Celsius) -> f64 {
    (12.0 * cycles_per_year / t_annual.value())
        * (dt.value() / 20.0).powi(4)
        * (TCY_ACTIVATION * (1.0 / 313.0 - 1.0 / t_max.guide_kelvin())).exp()
}

/// Peck humidity term: `(RH/70)^4.4 · e^(11604 · k · (1/293 − 1/(T + 273)))`
/// with reference RH₀ = 70 % and T₀ = 20 °C (FIDES 2009).
/// The exponent coefficient k is 0.9 for components
/// (FIDES 2009,...) and 0.8 for PCB and connectors
/// (FIDES 2009).
#[inline]
pub fn rh_peck(rh: RelativeHumidity, t: Celsius, k: f64) -> f64 {
    (rh.value() / 70.0).powf(4.4)
        * (INV_BOLTZMANN * k * (1.0 / 293.0 - 1.0 / t.guide_kelvin())).exp()
}

/// Basquin mechanical term: `(G_RMS / 0.5)^1.5` with reference amplitude
/// G_RMS0 = 0.5 Grms and p = 1.5 (FIDES 2009). Zero vibration yields 0.
#[inline]
pub fn mech(g: Grms) -> f64 {
    if g.value() <= 0.0 {
        0.0
    } else {
        (g.value() / 0.5).powf(1.5)
    }
}
