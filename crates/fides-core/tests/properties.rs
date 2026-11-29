//! Property-based invariants (brief §4.2), proptest-driven.
//!
//! Each test states its invariant and why the methodology guarantees it.
//! Domain-restricted generators keep inputs inside the Guide validity
//! domains of SPEC-CALC §2; a separate test asserts that stepping outside
//! any domain yields a typed error, never a number.

use fides_core::error::EngineError;
use fides_core::{Fides2009, PredictionEngine};
use model::component::*;
use model::profile::*;
use model::units::*;
use proptest::prelude::*;

/// A minimal two-phase profile (one OFF, one ON) with generated
/// environmental values; hours always sum to 8760 (FIDES 2009).
#[allow(clippy::too_many_arguments)]
fn profile(
    t_off: f64,
    t_on: f64,
    dt: f64,
    cycles: f64,
    t_max: f64,
    rh: f64,
    g: f64,
    on_hours: f64,
) -> MissionProfile {
    let phase = |name: &str, operating: bool, hours: f64, temp: f64, grms: f64| Phase {
        name: name.into(),
        operating,
        calendar_time: Hours(hours),
        ambient_temperature: Celsius(temp),
        cycling: ThermalCycling {
            delta_t: DeltaT(dt),
            cycle_duration: Hours(6.0),
            cycles_per_year: cycles,
            t_max: Celsius(t_max),
        },
        relative_humidity: RelativeHumidity(rh),
        vibration: Grms(grms),
        saline: SalinePollution::Low,
        environmental: EnvironmentalPollution::Low,
        application_pollution: ApplicationPollution::Low,
        protection: ProtectionLevel::NonHermetic,
    };
    MissionProfile {
        name: "prop".into(),
        phases: vec![
            phase("off", false, 8760.0 - on_hours, t_off, 0.0),
            phase("on", true, on_hours, t_on, g),
        ],
        pi_application: PiApplicationSpec::Imposed(vec![1.0, 2.0]),
        pi_ruggedising: PiRuggedisingSpec::Imposed(1.7),
        process: ProcessFactors { pi_process: 4.0 },
    }
}

fn resistor_chip() -> ComponentInstance {
    ComponentInstance {
        reference: "R".into(),
        quantity: 1,
        placement: Placement::DigitalNonInterface,
        quality: PartQuality::Default,
        family: FamilySpec::Resistor(ResistorInputs {
            subtype: SubtypeCode("ECRE_06".into()),
            power_ratio: PerPhase::uniform(0.3),
            network_size: 1,
        }),
    }
}

fn ceramic_cap() -> ComponentInstance {
    ComponentInstance {
        reference: "C".into(),
        quantity: 1,
        placement: Placement::DigitalInterface,
        quality: PartQuality::Default,
        family: FamilySpec::CeramicCapacitor(CapacitorInputs {
            subtype: SubtypeCode("ECCC_03".into()),
            voltage_ratio: PerPhase::uniform(0.4),
        }),
    }
}

fn ic_tqfp() -> ComponentInstance {
    ComponentInstance {
        reference: "U".into(),
        quantity: 1,
        placement: Placement::DigitalNonInterface,
        quality: PartQuality::Default,
        family: FamilySpec::IntegratedCircuit(IcInputs {
            case: SubtypeCode("ECIC_06".into()),
            chip: SubtypeCode("ECIC_59".into()),
            pins: 100,
            junction_rise: PerPhase::uniform(DeltaT(15.0)),
        }),
    }
}

/// Domain-safe generator ranges (SPEC-CALC §2), kept slightly inside the
/// bounds so monotonicity steps stay valid too.
fn env() -> impl Strategy<Value = (f64, f64, f64, f64, f64, f64, f64, f64)> {
    (
        -50.0..100.0f64,  // T_off
        -50.0..100.0f64,  // T_on
        1.0..150.0f64,    // ΔT_cycling
        1.0..2000.0f64,   // cycles/year
        -20.0..120.0f64,  // T_max_cycling
        1.0..99.0f64,     // RH
        0.0..19.0f64,     // Grms
        100.0..8000.0f64, // operating hours
    )
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// λ ≥ 0 and finite over the whole declared valid input domain, for a
    /// representative passive, capacitive and active component (the general
    /// model is a sum of products of non-negative factors —
    /// FIDES 2009).
    #[test]
    fn lambda_non_negative_and_finite((t_off, t_on, dt, n, t_max, rh, g, on_h) in env()) {
        let p = profile(t_off, t_on, dt, n, t_max, rh, g, on_h);
        for c in [resistor_chip(), ceramic_cap(), ic_tqfp()] {
            let pred = Fides2009.predict(&p, &c).unwrap();
            let l = pred.lambda_unit.value();
            prop_assert!(l.is_finite() && l >= 0.0, "lambda = {l}");
        }
    }

    /// Determinism: two invocations with identical input produce identical
    /// bits (brief §2.1) — sequential f64 arithmetic, fixed order.
    #[test]
    fn deterministic_bit_for_bit((t_off, t_on, dt, n, t_max, rh, g, on_h) in env()) {
        let p = profile(t_off, t_on, dt, n, t_max, rh, g, on_h);
        let c = ic_tqfp();
        let a = Fides2009.predict(&p, &c).unwrap();
        let b = Fides2009.predict(&p, &c).unwrap();
        prop_assert!(a.lambda_unit.value().to_bits() == b.lambda_unit.value().to_bits());
    }

    /// Additivity (brief §4.2): the reported λ equals the sum of its stress
    /// buckets exactly, and the system λ equals Σ quantity·λ exactly (the
    /// engine computes them that way — this guards against regressions).
    #[test]
    fn additivity((t_off, t_on, dt, n, t_max, rh, g, on_h) in env(), q in 1u32..5) {
        let p = profile(t_off, t_on, dt, n, t_max, rh, g, on_h);
        let mut c = resistor_chip();
        c.quantity = q;
        let pred = Fides2009.predict(&p, &c).unwrap();
        let b = &pred.breakdown;
        let sum = b.thermal.value() + b.thermal_cycling.value() + b.mechanical.value()
            + b.humidity.value() + b.thermo_electrical.value() + b.chemical.value()
            + b.electrical.value();
        prop_assert!(pred.lambda_unit.value().to_bits() == sum.to_bits());
        let sys = Fides2009.predict_system(&p, &[c.clone()]).unwrap();
        prop_assert!(sys.lambda_system.value().to_bits() == pred.lambda_total.value().to_bits());
    }

    /// Monotonicity in ambient temperature (brief §4.2): every stress factor
    /// is non-decreasing in the phase temperature — Arrhenius and Peck terms
    /// grow with T, cycling terms ignore it (FIDES 2009).
    /// Scope: holds for all families EXCEPT relays/switches, whose cold
    /// branch T′ = 40 − t makes the operating thermal factor decrease as a
    /// sub-zero phase warms toward 0 °C (docs/discrepancies/004) — a
    /// documented model property, not a bug.
    #[test]
    fn monotone_in_temperature((t_off, t_on, dt, n, t_max, rh, g, on_h) in env(), step in 1.0..20.0f64) {
        let p1 = profile(t_off, t_on, dt, n, t_max, rh, g, on_h);
        let p2 = profile(t_off + step.min(120.0 - t_off.max(0.0)), t_on + step.min(120.0 - t_on.max(0.0)), dt, n, t_max, rh, g, on_h);
        for c in [resistor_chip(), ceramic_cap(), ic_tqfp()] {
            let a = Fides2009.predict(&p1, &c).unwrap().lambda_unit.value();
            let b = Fides2009.predict(&p2, &c).unwrap().lambda_unit.value();
            prop_assert!(b >= a - a * 1e-12, "family {:?}: {b} < {a}", c.reference);
        }
    }

    /// Monotonicity in cycling amplitude and count: (ΔT/20)^1.9 / ^4 and the
    /// linear 12·N/t factor are non-decreasing (FIDES 2009).
    #[test]
    fn monotone_in_cycling((t_off, t_on, dt, n, t_max, rh, g, on_h) in env(), ddt in 1.0..20.0f64, dn in 1.0..500.0f64) {
        let base = profile(t_off, t_on, dt, n, t_max, rh, g, on_h);
        let more_dt = profile(t_off, t_on, (dt + ddt).min(179.0), n, t_max, rh, g, on_h);
        let more_n = profile(t_off, t_on, dt, n + dn, t_max, rh, g, on_h);
        for c in [resistor_chip(), ceramic_cap(), ic_tqfp()] {
            let a = Fides2009.predict(&base, &c).unwrap().lambda_unit.value();
            let b = Fides2009.predict(&more_dt, &c).unwrap().lambda_unit.value();
            let d = Fides2009.predict(&more_n, &c).unwrap().lambda_unit.value();
            prop_assert!(b >= a - a * 1e-12);
            prop_assert!(d >= a - a * 1e-12);
        }
    }

    /// Scale coherence (brief §4.2, adapted): the Guide fixes the year at
    /// 8760 h (FIDES 2009), so durations cannot be doubled wholesale;
    /// the exact linear relation the model does guarantee is that the
    /// cycling contribution scales linearly with the annual cycle count
    /// (the 12·N_annual/t_annual factor, FIDES 2009).
    #[test]
    fn cycling_bucket_linear_in_cycles((t_off, t_on, dt, n, t_max, rh, g, on_h) in env(), k in 1.5..4.0f64) {
        let p1 = profile(t_off, t_on, dt, n, t_max, rh, g, on_h);
        let p2 = profile(t_off, t_on, dt, n * k, t_max, rh, g, on_h);
        let c = ceramic_cap();
        let a = Fides2009.predict(&p1, &c).unwrap().breakdown.thermal_cycling.value();
        let b = Fides2009.predict(&p2, &c).unwrap().breakdown.thermal_cycling.value();
        let rel = (b - a * k).abs() / (a * k).max(f64::MIN_POSITIVE);
        prop_assert!(rel < 1e-9, "cycling bucket not linear in N: {b} vs {}", a * k);
    }
}

/// Out-of-domain inputs return a typed error, never a silently extrapolated
/// number (brief §4.2; bounds per SPEC-CALC §2).
#[test]
fn out_of_domain_is_a_typed_error() {
    let cases: [(&str, MissionProfile); 5] = [
        (
            "T ambient high",
            profile(25.0, 130.0, 20.0, 100.0, 40.0, 60.0, 2.0, 4000.0),
        ),
        (
            "T ambient low",
            profile(-60.0, 25.0, 20.0, 100.0, 40.0, 60.0, 2.0, 4000.0),
        ),
        (
            "dT cycling",
            profile(25.0, 25.0, 200.0, 100.0, 40.0, 60.0, 2.0, 4000.0),
        ),
        (
            "RH",
            profile(25.0, 25.0, 20.0, 100.0, 40.0, 120.0, 2.0, 4000.0),
        ),
        (
            "vibration",
            profile(25.0, 25.0, 20.0, 100.0, 40.0, 60.0, 25.0, 4000.0),
        ),
    ];
    for (what, p) in cases {
        match Fides2009.predict(&p, &resistor_chip()) {
            Err(EngineError::OutOfDomain { .. }) => {}
            other => panic!("{what}: expected OutOfDomain, got {other:?}"),
        }
    }
    // The one-year sum is validated too (FIDES 2009).
    let mut p = profile(25.0, 25.0, 20.0, 100.0, 40.0, 60.0, 2.0, 4000.0);
    p.phases[0].calendar_time = Hours(100.0);
    assert!(matches!(
        Fides2009.predict(&p, &resistor_chip()),
        Err(EngineError::PhaseHoursSum { .. })
    ));
}
