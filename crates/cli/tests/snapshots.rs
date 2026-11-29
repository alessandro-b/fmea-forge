//! Snapshot regression suite (brief §4.4, insta).
//!
//! Full CLI pipeline runs on representative BOMs against the approved
//! reference profile; the JSON reports are byte-stable snapshots. Any
//! numeric change in a refactor fails review explicitly — snapshots are
//! updated only via a human `cargo insta review`, never auto-accepted.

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
fn snapshot_small_bom() {
    let report = cli::predict(&fixture("small.csv"), &profile()).expect("small BOM predicts");
    insta::assert_snapshot!("small_bom_json", report.to_json());
}

#[test]
fn snapshot_mixed_new_families_bom() {
    let report = cli::predict(&fixture("mixed.csv"), &profile()).expect("mixed BOM predicts");
    insta::assert_snapshot!("mixed_bom_json", report.to_json());
}
