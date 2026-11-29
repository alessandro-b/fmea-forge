//! Phase-3 end-to-end (local only — the accept path never touches the
//! network): accepted AI suggestions land in the project database with
//! `ai_suggested_accepted` provenance and flow through recompute.

use std::path::{Path, PathBuf};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn profile() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../reference/mission-profile-example.yaml")
}

#[test]
fn accept_suggestion_end_to_end() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("demo.db");
    cli::fmea_cmd::project_init(&db, "demo", "open").unwrap();
    cli::fmea_cmd::project_import(
        &db,
        Some(&fixture("small.csv")),
        Some(&profile()),
        Some(&fixture("small-fmea.yaml")),
    )
    .unwrap();
    cli::fmea_cmd::fmea_compute(&db).unwrap();

    // A suggestions file as `ai suggest-modes` would write it.
    let suggestions = dir.path().join("suggestions.yaml");
    std::fs::write(
        &suggestions,
        r#"suggestions:
  - id: S1
    function_id: PSU.F1
    mode_name: "5V out of tolerance"
    effect: ignored (mode exists)
    severity_hint: 6
    cause_name: Aluminium capacitor capacitance loss
    components:
      - reference: C2
        share: 0.12
    detection_hint: 7
    rationale: wear-out parameter drift share from the reference catalogue
"#,
    )
    .unwrap();

    let summary = cli::ai_cmd::accept(&db, &suggestions, &["S1".to_string()]).unwrap();
    assert!(summary.contains("accepted 1 suggestion"));

    // The stored definition now carries the AI cause with its provenance,
    // attached to the existing mode.
    let store = storage::Store::open(&db).unwrap();
    let fmea = store.load_fmea_definition().unwrap();
    let cause = fmea
        .causes
        .iter()
        .find(|c| c.name == "Aluminium capacitor capacitance loss")
        .expect("merged cause present");
    assert_eq!(
        cause.provenance,
        model::fmea::Provenance::AiSuggestedAccepted
    );
    assert_eq!(cause.mode_id, "PSU.F1.M2"); // attached to the existing mode by name
    drop(store);

    // Recompute derives an Occurrence for the new cause like any other.
    cli::fmea_cmd::fmea_compute(&db).unwrap();
    let store = storage::Store::open(&db).unwrap();
    let results = store.cause_results().unwrap();
    let (_lambda, ppm, occurrence, rpn) = results[&cause.id];
    assert!(ppm > 0.0);
    assert!(occurrence >= 1);
    assert!(rpn >= 1);
}

/// The deterministic gap detector (plain code, never AI).
#[test]
fn deterministic_gaps_detect_unlinked_components() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("demo.db");
    cli::fmea_cmd::project_init(&db, "demo", "open").unwrap();
    cli::fmea_cmd::project_import(
        &db,
        Some(&fixture("small.csv")),
        Some(&profile()),
        Some(&fixture("small-fmea.yaml")),
    )
    .unwrap();
    let store = storage::Store::open(&db).unwrap();
    let bom = store
        .document(storage::DocumentKind::BomCsv)
        .unwrap()
        .unwrap();
    let fmea: model::fmea::FmeaDefinition = serde_yaml::from_str(
        &store
            .document(storage::DocumentKind::FmeaYaml)
            .unwrap()
            .unwrap(),
    )
    .unwrap();
    let mut reader = csv::ReaderBuilder::new()
        .trim(csv::Trim::All)
        .from_reader(bom.as_bytes());
    let components: Vec<(String, String, String)> = reader
        .deserialize::<cli::bom::BomRow>()
        .map(|r| {
            let r = r.unwrap();
            (r.reference, r.family, r.subtype.unwrap_or_default())
        })
        .collect();
    let gaps = cli::ai_cmd::deterministic_gaps(&components, Some(&fmea));
    // small-fmea.yaml never links D1, CN1 or PCB.
    assert!(gaps.iter().any(|g| g.contains("D1")));
    assert!(gaps.iter().any(|g| g.contains("CN1")));
    assert!(gaps.iter().any(|g| g.contains("PCB")));
}
