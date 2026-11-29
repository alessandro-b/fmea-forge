//! Storage round-trip: what goes into the database comes back identical
//! (definition, λ rows, results), and migrations are idempotent.

use fmea_core::{CauseResult, FmeaResults, ModeResult};
use model::fmea::*;
use model::project::Confidentiality;
use model::units::Fit;
use storage::{DocumentKind, Store};

fn definition() -> FmeaDefinition {
    FmeaDefinition {
        schema: "fmea/v1".into(),
        fmeda: None,
        occurrence_mapping: OccurrenceMapping {
            service_life_hours: 131_400.0,
            thresholds: (2..=10).rev().map(|c| (c as u8, 10f64.powi(c))).collect(),
            source: "test-mapping".into(),
        },
        blocks: vec![FunctionalBlock {
            id: "B1".into(),
            name: "Block".into(),
            description: "desc".into(),
        }],
        functions: vec![Function {
            id: "F1".into(),
            block_id: "B1".into(),
            name: "Fn".into(),
        }],
        failure_modes: vec![FailureMode {
            id: "M1".into(),
            function_id: "F1".into(),
            name: "Mode".into(),
            effect: "Effect".into(),
            severity: Rating(7),
        }],
        causes: vec![Cause {
            id: "C1".into(),
            mode_id: "M1".into(),
            name: "Cause".into(),
            components: vec![ComponentShare {
                reference: "R1".into(),
                share: 0.36,
            }],
            prevention_control: "prev".into(),
            detection_control: "det".into(),
            detection: Rating(5),
            provenance: Provenance::DerivedFromLambda,
            fmeda: None,
        }],
    }
}

#[test]
fn definition_documents_and_results_round_trip() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("p.db");

    let mut store = Store::open(&path).unwrap();
    store
        .set_project("demo", Confidentiality::Restricted)
        .unwrap();
    store
        .store_document(DocumentKind::BomCsv, "reference,family\n")
        .unwrap();

    let def = definition();
    store.store_fmea_definition(&def).unwrap();
    let results = FmeaResults {
        causes: vec![CauseResult {
            cause_id: "C1".into(),
            lambda: Fit(1.25),
            probability_ppm: 164.2,
            occurrence: 3,
            rpn: 105,
        }],
        modes: vec![ModeResult {
            mode_id: "M1".into(),
            lambda: Fit(1.25),
            occurrence: 3,
            max_rpn: 105,
        }],
    };
    store.store_fmea_results(&results).unwrap();
    drop(store);

    // Re-open: migration is idempotent, everything reads back.
    let store = Store::open(&path).unwrap();
    assert_eq!(store.meta("project_name").unwrap().as_deref(), Some("demo"));
    assert_eq!(
        store.meta("confidentiality").unwrap().as_deref(),
        Some("restricted")
    );
    assert_eq!(
        store.document(DocumentKind::BomCsv).unwrap().as_deref(),
        Some("reference,family\n")
    );
    let loaded = store.load_fmea_definition().unwrap();
    assert_eq!(loaded, def);
    let causes = store.cause_results().unwrap();
    assert_eq!(causes.get("C1"), Some(&(1.25, 164.2, 3u8, 105u32)));
    let modes = store.mode_results().unwrap();
    assert_eq!(modes.get("M1"), Some(&(1.25, 3u8, 105u32)));
}
