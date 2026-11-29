//! N-version cross-checks (brief §4.3): the three most complex formula
//! chains are recomputed by two additional independent versions each and
//! must agree with the primary implementation within 1e-6 relative over a
//! proptest-generated sweep.
//!
//! The alternates are written from the SPEC-CALC text in deliberately
//! different computational styles (log-domain algebra in `alt_a`, stepwise
//! tabulated evaluation in `alt_b`) and live only under tests/ — they never
//! ship. Agreement is coherence, not correctness: the golden suite remains
//! the authority (§4.1). A further, fully independent cross-implementation
//! exists outside this crate (`tools/verify-prototype/fides_verify.py`,
//! Python), which reproduced the reference tool at machine precision.
//!
//! Chains under test:
//! 1. Thermal-cycling solder-joint chain (Norris-Landzberg, FIDES 2009).
//! 2. Π_induced chain (FIDES 2009 + detailed Π_application FIDES 2009).
//! 3. Relay operating thermal chain with the conditional T′ (FIDES 2009).

mod alt_a;
mod alt_b;

use fides_core::data::relay_switch as rs;
use fides_core::induced;
use fides_core::stress;
use model::component::Placement;
use model::units::{Celsius, DeltaT, Hours};
use proptest::prelude::*;

fn close(a: f64, b: f64) -> bool {
    if a == 0.0 && b == 0.0 {
        return true;
    }
    (a - b).abs() / a.abs().max(b.abs()) < 1e-6
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    /// Chain 1: TCY_SOLDER — primary vs log-domain vs stepwise.
    #[test]
    fn tcy_solder_three_versions(
        n in 1.0..5000.0f64,
        t in 10.0..8760.0f64,
        theta in 0.1..48.0f64,
        dt in 1.0..179.0f64,
        tmax in -20.0..124.0f64,
    ) {
        let primary = stress::tcy_solder(n, Hours(t), Hours(theta), DeltaT(dt), Celsius(tmax));
        let a = alt_a::tcy_solder_log(n, t, theta, dt, tmax);
        let b = alt_b::tcy_solder_steps(n, t, theta, dt, tmax);
        prop_assert!(close(primary, a), "primary {primary} vs alt_a {a}");
        prop_assert!(close(primary, b), "primary {primary} vs alt_b {b}");
    }

    /// Chain 2: Π_induced with the detailed Π_application grid.
    #[test]
    fn pi_induced_three_versions(
        grades in proptest::collection::vec(0u8..3, 8),
        rugg in 1.0..2.02f64,
        cs in 1.5..8.2f64,
        placement_idx in 0usize..6,
    ) {
        let placements = [
            Placement::DigitalNonInterface,
            Placement::DigitalInterface,
            Placement::AnalogueLowLevelNonInterface,
            Placement::AnalogueLowLevelInterface,
            Placement::AnaloguePowerNonInterface,
            Placement::AnaloguePowerInterface,
        ];
        let place = induced::pi_placement(placements[placement_idx]);
        // Primary: engine functions.
        let spec = model::profile::PiApplicationSpec::Detailed(
            grades.iter().map(|&g| vec![match g {
                0 => model::profile::CriterionGrade::Favourable,
                1 => model::profile::CriterionGrade::Moderate,
                _ => model::profile::CriterionGrade::Unfavourable,
            }]).collect(),
        );
        let app = induced::pi_application_per_phase(&spec, 1).unwrap()[0];
        let primary = induced::pi_induced(place, app, rugg, cs);
        let a = alt_a::pi_induced_log(place, &grades, rugg, cs);
        let b = alt_b::pi_induced_steps(place, &grades, rugg, cs);
        prop_assert!(close(primary, a), "primary {primary} vs alt_a {a}");
        prop_assert!(close(primary, b), "primary {primary} vs alt_b {b}");
    }

    /// Chain 3: relay operating thermal factor (γ-less: without the
    /// weight·λ0·Π_induced wrapper, which chains 1-2 already cover).
    #[test]
    fn relay_thermal_three_versions(
        t_amb in -55.0..125.0f64,
        rise in 0.0..60.0f64,
        chem in 0.0..8.0f64,
        man in 0.0..30.0f64,
        gold in proptest::bool::ANY,
        below2a in proptest::bool::ANY,
        pole_dt in 0u32..4,
        pole_st in 0u32..4,
    ) {
        let t_eff = t_amb + rise;
        let finish = if gold { model::component::ContactFinish::GoldPlated } else { model::component::ContactFinish::Silver };
        let brk = if below2a { model::component::BreakingCapacity::Below2A } else { model::component::BreakingCapacity::Above2A };
        // Primary: the same building blocks the relay family model uses.
        let (pi_me_c, _) = rs::contact_factors(finish);
        let (pi_th_brk, _, _) = rs::relay_breaking_factors(brk);
        let pi_pole = rs::pi_pole(pole_dt, pole_st);
        let pi_man = rs::pi_manoeuvres(man);
        let pi_th_contact = if t_eff <= 125.0 { 1.0 } else { pi_me_c * pi_pole };
        let primary = 0.29 * (1.0 + chem) * pi_man * pi_th_contact * pi_th_brk
            * (11604.0 * 0.25 * (1.0 / 313.0 - 1.0 / (273.0 + rs::t_prime(t_eff)))).exp();
        let a = alt_a::relay_thermal_log(t_eff, chem, man, gold, below2a, pole_dt, pole_st);
        let b = alt_b::relay_thermal_steps(t_eff, chem, man, gold, below2a, pole_dt, pole_st);
        prop_assert!(close(primary, a), "primary {primary} vs alt_a {a}");
        prop_assert!(close(primary, b), "primary {primary} vs alt_b {b}");
    }
}
