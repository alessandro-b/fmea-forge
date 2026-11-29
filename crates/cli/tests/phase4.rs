//! Phase-4 end-to-end: FMEDA classifications in the FMEA YAML flow through
//! compute (metrics persisted + summarized) and export.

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
fn fmeda_end_to_end() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("demo.db");
    cli::fmea_cmd::project_init(&db, "demo", "open").unwrap();
    cli::fmea_cmd::project_import(
        &db,
        Some(&fixture("small.csv")),
        Some(&profile()),
        Some(&fixture("small-fmea-fmeda.yaml")),
    )
    .unwrap();

    let summary = cli::fmea_cmd::fmea_compute(&db).unwrap();
    insta::assert_snapshot!("phase4_compute_summary", summary);

    // Metrics persisted; consistency checks against the stored λ results.
    let store = storage::Store::open(&db).unwrap();
    let (values, targets) = store.fmeda_result().unwrap().expect("fmeda stored");
    let lambda_item = values["lambda_item"];
    let du = values["du"];
    assert!(lambda_item > 0.0);
    // SPFM = 1 - du/λ_item (Eq. C.5) reproduced from the stored pieces.
    assert!((values["spfm"] - (1.0 - du / lambda_item)).abs() < 1e-12);
    // ISO vs simplified LFM ordering (du > 0 in this fixture).
    assert!(values["lfm_iso"] < values["lfm_simplified"]);
    // PMHF includes the declared dual-point pair on top of first-order.
    assert!(values["pmhf_per_hour"] > du * 1e-9);
    assert_eq!(values["dual_point_pairs"], 1.0);
    let (asil, _, _, _) = targets.expect("ASIL declared in fixture");
    assert_eq!(asil, "B");
    drop(store);

    // Export carries the FMEDA content without error.
    let out = dir.path().join("fmea.xlsx");
    cli::xlsx::export_xlsx(&db, &out).unwrap();
    assert!(out.exists());
}
