//! Phase-2 end-to-end: init → import → compute → export on the demo
//! fixtures, with a snapshot of the computed FMEA numbers and a structural
//! check of the exported workbook.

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
fn end_to_end_project_pipeline() {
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

    let summary = cli::fmea_cmd::fmea_compute(&db).unwrap();
    insta::assert_snapshot!("phase2_compute_summary", summary);

    // The persisted per-cause numbers are the real regression surface:
    // λ, ppm, derived O and RPN for every cause, in a stable order.
    let store = storage::Store::open(&db).unwrap();
    let mut lines = String::new();
    for (cause_id, (lambda, ppm, occurrence, rpn)) in store.cause_results().unwrap() {
        lines.push_str(&format!(
            "{cause_id}: lambda={lambda:.6} ppm={ppm:.3} O={occurrence} RPN={rpn}\n"
        ));
    }
    insta::assert_snapshot!("phase2_cause_results", lines);

    // Export and verify the workbook structure (xlsx = zip of XML parts).
    let out = dir.path().join("fmea.xlsx");
    cli::xlsx::export_xlsx(&db, &out).unwrap();
    let file = std::fs::File::open(&out).unwrap();
    let mut zip = zip::ZipArchive::new(file).unwrap();
    let names: Vec<String> = (0..zip.len())
        .map(|i| zip.by_index(i).unwrap().name().to_string())
        .collect();
    for sheet in [
        "xl/worksheets/sheet1.xml",
        "xl/worksheets/sheet2.xml",
        "xl/worksheets/sheet3.xml",
        "xl/worksheets/sheet4.xml",
    ] {
        assert!(
            names.iter().any(|n| n == sheet),
            "missing {sheet} in workbook: {names:?}"
        );
    }
}

/// Occurrence must be derived, never invented: recomputing with the same
/// inputs yields identical persisted results (determinism through the whole
/// pipeline including SQLite round-trips).
#[test]
fn recompute_is_deterministic() {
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
    let store = storage::Store::open(&db).unwrap();
    let first = store.cause_results().unwrap();
    drop(store);
    cli::fmea_cmd::fmea_compute(&db).unwrap();
    let store = storage::Store::open(&db).unwrap();
    let second = store.cause_results().unwrap();
    assert_eq!(first, second);
}
