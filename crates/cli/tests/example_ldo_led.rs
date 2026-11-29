//! The minimal worked example (examples/ldo-led): an LDO regulator with a
//! power-OK LED and an error LED — 7 components, 9 causes — through the
//! whole pipeline. Keeps the README's quoted numbers honest.

use std::path::{Path, PathBuf};

fn repo(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(rel)
}

#[test]
fn ldo_led_worked_example_end_to_end() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("ldo.db");

    cli::fmea_cmd::project_init(&db, "LDO + status LEDs demo", "open").unwrap();
    cli::fmea_cmd::project_import(
        &db,
        Some(&repo("examples/ldo-led/bom.csv")),
        Some(&repo("examples/ldo-led/profile.yaml")),
        Some(&repo("examples/ldo-led/fmea.yaml")),
    )
    .unwrap();

    let summary = cli::fmea_cmd::fmea_compute(&db).unwrap();
    insta::assert_snapshot!("example_ldo_led_summary", summary);

    let store = storage::Store::open(&db).unwrap();
    let lambda_system: f64 = store
        .meta("lambda_system_fit")
        .unwrap()
        .unwrap()
        .parse()
        .unwrap();
    // The README quotes 49.081066 FIT; hold it to display precision here
    // (the snapshot above pins the exact printed digits).
    assert!((lambda_system - 49.081066).abs() < 1e-6);

    // The example's teaching points, asserted:
    // the hot part (the LDO) dominates the board...
    let totals = store.lambda_totals().unwrap();
    let u1 = totals["U1"].value();
    assert!(u1 > lambda_system / 2.0, "U1 should dominate: {u1}");
    // ...and the more-stressed twin capacitor computes a higher lambda.
    assert!(totals["C2"].value() > totals["C1"].value());

    // FMEDA: all 9 causes are classified, ASIL B declared, every target met
    // (SPFM barely — the uncovered share of the LDO drift dominates Σdu).
    let (values, targets) = store.fmeda_result().unwrap().expect("fmeda stored");
    assert!((values["lambda_item"] - lambda_system).abs() < 1e-9);
    assert!(values["spfm"] > 0.90 && values["spfm"] < 0.91);
    let (asil, spfm_pass, lfm_pass, pmhf_pass) = targets.expect("ASIL B targets evaluated");
    assert_eq!(asil, "B");
    assert!(spfm_pass && lfm_pass && pmhf_pass);
}
