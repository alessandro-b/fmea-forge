//! Unit-level tests for the individual formula blocks (brief §4 test
//! pyramid, unit layer). Each assertion is an identity the SPEC-CALC text
//! forces by construction (reference temperatures, caps, branch points) —
//! no new numeric authority is introduced here; end-to-end numbers remain
//! the golden suite's job.

use fides_core::data::relay_switch as rs;
use fides_core::induced;
use fides_core::process;
use fides_core::stress;
use model::component::{Epsilon, Grade, PerPhase};
use model::component::{FamilySpec, PartQuality, Placement, ResistorInputs, SubtypeCode};
use model::profile::{PiApplicationSpec, PiRuggedisingSpec, RuggedisingAnswer, RuggedisingMark};
use model::units::{Celsius, DeltaT, Hours};

fn resistor_family() -> FamilySpec {
    FamilySpec::Resistor(ResistorInputs {
        subtype: SubtypeCode("ECRE_06".into()),
        power_ratio: PerPhase::uniform(0.1),
        network_size: 1,
    })
}

/// ARR(Ea, 20 °C) = e^0 = 1 for every activation energy: 293 K is the
/// Guide's reference temperature (SPEC-CALC §5).
#[test]
fn arrhenius_is_one_at_reference_temperature() {
    for ea in [0.15, 0.4, 0.7] {
        assert_eq!(stress::arrhenius(ea, Celsius(20.0)), 1.0);
    }
}

/// TCY_SOLDER: cycle duration is capped at 2 h — θ = 2 and θ = 10 give the
/// same factor; and at T_max = 40 °C the Arrhenius part is e^0
/// (SPEC-CALC §5, FIDES 2009).
#[test]
fn tcy_solder_caps_and_reference() {
    let base = stress::tcy_solder(
        100.0,
        Hours(8760.0),
        Hours(2.0),
        DeltaT(20.0),
        Celsius(40.0),
    );
    let capped = stress::tcy_solder(
        100.0,
        Hours(8760.0),
        Hours(10.0),
        DeltaT(20.0),
        Celsius(40.0),
    );
    assert_eq!(base, capped);
    // At ΔT = 20 and T_max = 40: amplitude and thermal factors are both 1,
    // leaving exactly the 12·N/t frequency factor.
    let expected = 12.0 * 100.0 / 8760.0;
    assert!((base - expected).abs() < 1e-15);
}

/// MECH(0.5 Grms) = 1: 0.5 is the Guide's reference vibration level.
#[test]
fn mech_is_one_at_reference_level() {
    assert_eq!(stress::mech(model::units::Grms(0.5)), 1.0);
}

/// RH_PECK at RH = 70 % and T = 20 °C is 1 for both Peck coefficients
/// (reference humidity 70 %, reference temperature 293 K).
#[test]
fn peck_is_one_at_reference_point() {
    for k in [0.8, 0.9] {
        let v = stress::rh_peck(model::units::RelativeHumidity(70.0), Celsius(20.0), k);
        assert!((v - 1.0).abs() < 1e-15, "k={k}: {v}");
    }
}

/// Π_placement values are the Guide's table (FIDES 2009).
#[test]
fn placement_table() {
    assert_eq!(induced::pi_placement(Placement::DigitalNonInterface), 1.0);
    assert_eq!(
        induced::pi_placement(Placement::AnalogueLowLevelNonInterface),
        1.3
    );
    assert_eq!(induced::pi_placement(Placement::DigitalInterface), 1.6);
    assert_eq!(
        induced::pi_placement(Placement::AnaloguePowerNonInterface),
        1.6
    );
    assert_eq!(
        induced::pi_placement(Placement::AnalogueLowLevelInterface),
        2.0
    );
    assert_eq!(
        induced::pi_placement(Placement::AnaloguePowerInterface),
        2.5
    );
}

/// Detailed Π_application with every criterion Favourable is exactly 1:
/// the eight weights sum to 66 and the mark is 1 (FIDES 2009).
#[test]
fn application_all_favourable_is_one() {
    let spec =
        PiApplicationSpec::Detailed(vec![vec![model::profile::CriterionGrade::Favourable; 1]; 8]);
    let values = induced::pi_application_per_phase(&spec, 1).unwrap();
    assert!((values[0] - 1.0).abs() < 1e-15);
}

/// Detailed Π_ruggedising with every recommendation at N4 (mark 3) gives
/// recom_grade = 1 → Π = e^0 = 1 (FIDES 2009).
#[test]
fn ruggedising_all_n4_is_one() {
    let answers: Vec<RuggedisingAnswer> = model::profile::RUGGEDISING_WEIGHTS
        .iter()
        .map(|&weight| RuggedisingAnswer {
            weight,
            mark: Some(RuggedisingMark::N4),
        })
        .collect();
    let spec = PiRuggedisingSpec::Detailed(answers);
    let v = induced::pi_ruggedising(&spec).unwrap();
    assert!((v - 1.0).abs() < 1e-15);
}

/// Π_induced with all base factors at 1 is 1 for any sensitivity
/// (1^x = 1).
#[test]
fn induced_identity() {
    for cs in [1.5, 5.2, 8.2] {
        assert!((induced::pi_induced(1.0, 1.0, 1.0, cs) - 1.0).abs() < 1e-15);
    }
}

/// Π_PM defaults: 1.7 for active parts, 1.6 otherwise (FIDES 2009);
/// and an evaluated validation case (QA 2/2, RA 2, ε 3 on an active part):
/// Part_Grade = (2+2+2)·3/36 = 0.5 → Π_PM = e^(1.39·0.5 − 0.69) ≈ 1.005.
#[test]
fn part_manufacturing_values() {
    let active = FamilySpec::IntegratedCircuit(model::component::IcInputs {
        case: SubtypeCode("ECIC_06".into()),
        chip: SubtypeCode("ECIC_59".into()),
        pins: 100,
        junction_rise: PerPhase::uniform(DeltaT(0.0)),
    });
    assert_eq!(
        process::pi_pm("u", &active, &PartQuality::Default).unwrap(),
        1.7
    );
    assert_eq!(
        process::pi_pm("r", &resistor_family(), &PartQuality::Default).unwrap(),
        1.6
    );

    let evaluated = PartQuality::Evaluated {
        qa_manufacturer: Grade(2),
        qa_component: Grade(2),
        ra_component: Some(Grade(2)),
        epsilon: Epsilon(3),
    };
    let v = process::pi_pm("u", &active, &evaluated).unwrap();
    let expected = (1.39f64 * 0.5 - 0.69).exp();
    assert!((v - expected).abs() < 1e-15);
    assert!((v - 1.005).abs() < 1e-3); // the validation-case figure
}

/// Relay/switch helper branches (SPEC-CALC §6.13/§6.14, discrepancy 004):
/// T′ cold branch 40 − t, plateau at 40, identity above; Π_pole formula;
/// Π_manoeuvres √n only above 1/h.
#[test]
fn relay_switch_branches() {
    assert_eq!(rs::t_prime(-10.0), 50.0);
    assert_eq!(rs::t_prime(0.0), 40.0);
    assert_eq!(rs::t_prime(20.0), 40.0);
    assert_eq!(rs::t_prime(60.0), 60.0);

    assert_eq!(rs::pi_pole(1, 0), 1.75);
    assert_eq!(rs::pi_pole(0, 1), 1.0);
    assert_eq!(rs::pi_pole(2, 1), 3.5);

    assert_eq!(rs::pi_manoeuvres(0.5), 1.0);
    assert_eq!(rs::pi_manoeuvres(1.0), 1.0);
    assert_eq!(rs::pi_manoeuvres(4.0), 2.0);
}
