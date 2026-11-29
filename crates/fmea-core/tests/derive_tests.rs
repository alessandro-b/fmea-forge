//! fmea-core tests: mapping validation, derivation invariants, structural
//! typed errors. Each test opens with its invariant (brief §4 style).

use std::collections::BTreeMap;

use fmea_core::derive::{occurrence_class, probability_ppm, validate_mapping};
use fmea_core::{compute_fmea, FmeaError};
use model::fmea::*;
use model::units::Fit;
use proptest::prelude::*;

fn mapping() -> OccurrenceMapping {
    OccurrenceMapping {
        service_life_hours: 131_400.0,
        thresholds: vec![
            (10, 100_000.0),
            (9, 50_000.0),
            (8, 20_000.0),
            (7, 10_000.0),
            (6, 5_000.0),
            (5, 2_000.0),
            (4, 1_000.0),
            (3, 500.0),
            (2, 100.0),
        ],
        source: "test".into(),
    }
}

fn tiny_definition() -> FmeaDefinition {
    FmeaDefinition {
        schema: "fmea/v1".into(),
        occurrence_mapping: mapping(),
        fmeda: None,
        blocks: vec![FunctionalBlock {
            id: "B".into(),
            name: "B".into(),
            description: String::new(),
        }],
        functions: vec![Function {
            id: "F".into(),
            block_id: "B".into(),
            name: "F".into(),
        }],
        failure_modes: vec![FailureMode {
            id: "M".into(),
            function_id: "F".into(),
            name: "M".into(),
            effect: "E".into(),
            severity: Rating(8),
        }],
        causes: vec![Cause {
            id: "C".into(),
            mode_id: "M".into(),
            name: "C".into(),
            components: vec![ComponentShare {
                reference: "R1".into(),
                share: 0.5,
            }],
            prevention_control: String::new(),
            detection_control: String::new(),
            detection: Rating(4),
            provenance: Provenance::Human,
            fmeda: None,
        }],
    }
}

fn lambdas(fit: f64) -> BTreeMap<String, Fit> {
    BTreeMap::from([("R1".to_string(), Fit(fit))])
}

/// A well-formed mapping validates; broken class sets / non-monotone
/// thresholds / bad service life are typed errors (never a wrong O).
#[test]
fn mapping_validation() {
    assert!(validate_mapping(&mapping()).is_ok());

    let mut bad = mapping();
    bad.service_life_hours = 0.0;
    assert!(matches!(
        validate_mapping(&bad),
        Err(FmeaError::ServiceLife { .. })
    ));

    let mut bad = mapping();
    bad.thresholds[3].1 = 200_000.0; // not decreasing
    assert!(matches!(
        validate_mapping(&bad),
        Err(FmeaError::Thresholds { .. })
    ));

    let mut bad = mapping();
    bad.thresholds.remove(0); // missing class 10
    assert!(matches!(
        validate_mapping(&bad),
        Err(FmeaError::Thresholds { .. })
    ));
}

/// End-to-end tiny case: λ 100 FIT × share 0.5 over 131,400 h →
/// λ·T = 50·10⁻⁹·131400 = 6.57·10⁻³ →
/// ppm = (1 − e^(−0.00657))·10⁶ ≈ 6548.46 → O 6 → RPN 8·6·4 = 192.
#[test]
fn derivation_worked_example() {
    let results = compute_fmea(&tiny_definition(), &lambdas(100.0)).unwrap();
    let c = &results.causes[0];
    assert!((c.lambda.value() - 50.0).abs() < 1e-12);
    assert!(
        (c.probability_ppm - 6548.465).abs() < 0.01,
        "ppm = {}",
        c.probability_ppm
    );
    assert_eq!(c.occurrence, 6);
    assert_eq!(c.rpn, 8 * 6 * 4);
    // Mode aggregates its single cause.
    assert_eq!(results.modes[0].occurrence, 6);
    assert_eq!(results.modes[0].max_rpn, 192);
}

/// Structural problems are typed errors: dangling references, bad shares,
/// causes without components (no λ → no derivable O).
#[test]
fn structural_typed_errors() {
    let mut d = tiny_definition();
    d.causes[0].mode_id = "nope".into();
    assert!(matches!(
        compute_fmea(&d, &lambdas(1.0)),
        Err(FmeaError::DanglingReference {
            target: "failure mode",
            ..
        })
    ));

    let mut d = tiny_definition();
    d.causes[0].components[0].share = 1.5;
    assert!(matches!(
        compute_fmea(&d, &lambdas(1.0)),
        Err(FmeaError::ShareRange { .. })
    ));

    let mut d = tiny_definition();
    d.causes[0].components.clear();
    assert!(matches!(
        compute_fmea(&d, &lambdas(1.0)),
        Err(FmeaError::NoComponents { .. })
    ));

    let mut d = tiny_definition();
    d.causes[0].components[0].reference = "missing".into();
    assert!(matches!(
        compute_fmea(&d, &lambdas(1.0)),
        Err(FmeaError::DanglingReference {
            target: "BOM component",
            ..
        })
    ));
}

proptest! {
    /// O is non-decreasing in λ (the mapping thresholds are validated
    /// monotone, and ppm is monotone in λ), and the derivation is
    /// deterministic bit-for-bit.
    #[test]
    fn occurrence_monotone_and_deterministic(l1 in 0.0..1e6f64, l2 in 0.0..1e6f64) {
        let m = mapping();
        let (lo, hi) = if l1 <= l2 { (l1, l2) } else { (l2, l1) };
        let o_lo = occurrence_class(&m, probability_ppm(Fit(lo), m.service_life_hours));
        let o_hi = occurrence_class(&m, probability_ppm(Fit(hi), m.service_life_hours));
        prop_assert!(o_lo <= o_hi);
        // Determinism.
        let a = probability_ppm(Fit(l1), m.service_life_hours);
        let b = probability_ppm(Fit(l1), m.service_life_hours);
        prop_assert!(a.to_bits() == b.to_bits());
    }

    /// RPN stays within 1..=1000 for valid ratings and any λ.
    #[test]
    fn rpn_bounds(lambda in 0.0..1e7f64, s in 1u8..=10, d in 1u8..=10) {
        let mut def = tiny_definition();
        def.failure_modes[0].severity = Rating(s);
        def.causes[0].detection = Rating(d);
        let r = compute_fmea(&def, &lambdas(lambda)).unwrap();
        prop_assert!((1..=1000).contains(&r.causes[0].rpn));
    }
}
