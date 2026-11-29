//! `validate` collects every problem in one pass instead of stopping at
//! the first typed error.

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
fn valid_inputs_report_ok() {
    let report = cli::validate_cmd::validate(
        &fixture("small.csv"),
        &profile(),
        Some(&fixture("small-fmea-fmeda.yaml")),
    )
    .unwrap();
    assert!(report.errors.is_empty(), "{:?}", report.errors);
    assert!(report.summary.starts_with("OK"));
    assert!(report.summary.contains("FMEDA-classified"));
}

#[test]
fn broken_inputs_collect_all_errors() {
    let dir = tempfile::tempdir().unwrap();

    // Three independent BOM problems: unknown family, unknown subtype code,
    // and a negative power ratio (engine-level error; note ratios > 1 are
    // deliberately legal — overstress exists). Rows are built
    // by column name so no comma-counting can silently misplace a value.
    const HEADERS: [&str; 29] = [
        "reference",
        "family",
        "subtype",
        "appendix",
        "placement",
        "quantity",
        "qa_manufacturer",
        "qa_component",
        "ra_component",
        "epsilon",
        "pins",
        "elements",
        "network_size",
        "layers",
        "connections",
        "contacts",
        "mating_cycles_per_year",
        "t_max_manufacturer_c",
        "n_dt",
        "n_st",
        "switch_type",
        "pi_process_asic",
        "rise_c",
        "p_ratio",
        "v_ratio",
        "i_ratio",
        "u_ratio",
        "manoeuvres_per_hour",
        "i_out_ratio",
    ];
    let row = |values: &[(&str, &str)]| -> String {
        HEADERS
            .iter()
            .map(|h| {
                values
                    .iter()
                    .find(|(k, _)| k == h)
                    .map(|(_, v)| *v)
                    .unwrap_or("")
            })
            .collect::<Vec<_>>()
            .join(",")
    };
    let resistor = |reference: &str, family: &str, subtype: &str, p_ratio: &str| {
        row(&[
            ("reference", reference),
            ("family", family),
            ("subtype", subtype),
            ("placement", "digital-non-interface"),
            ("quantity", "1"),
            ("p_ratio", p_ratio),
        ])
    };
    let bom = dir.path().join("broken.csv");
    std::fs::write(
        &bom,
        format!(
            "{}\n{}\n{}\n{}\n{}\n",
            HEADERS.join(","),
            resistor("R1", "ECXX", "ECRE_06", "0.3"), // unknown family
            resistor("R2", "ECRE", "ECRE_99", "0.3"), // unknown subtype
            resistor("R3", "ECRE", "ECRE_06", "-0.3"), // negative ratio
            resistor("R4", "ECRE", "ECRE_06", "0.3"), // valid
        ),
    )
    .unwrap();

    // A dangling FMEA reference on top.
    let fmea = dir.path().join("broken-fmea.yaml");
    std::fs::write(
        &fmea,
        r#"schema: fmea/v1
occurrence_mapping:
  source: test
  service_life_hours: 131400
  thresholds:
    [[10, 100000], [9, 50000], [8, 20000], [7, 10000], [6, 5000],
     [5, 2000], [4, 1000], [3, 500], [2, 100]]
blocks: [{ id: B, name: B }]
functions: [{ id: F, block_id: B, name: F }]
failure_modes: [{ id: M, function_id: F, name: M, effect: E, severity: 5 }]
causes:
  - id: C
    mode_id: M
    name: C
    components: [{ reference: NO-SUCH-PART, share: 0.5 }]
    detection: 5
"#,
    )
    .unwrap();

    let report = cli::validate_cmd::validate(&bom, &profile(), Some(&fmea)).unwrap();
    // All four problems in one pass: R1 unknown family, R2 unknown subtype,
    // R3 negative power ratio (engine-level), FMEA dangling component.
    assert_eq!(report.errors.len(), 4, "{:?}", report.errors);
    assert!(report.errors.iter().any(|e| e.contains("ECXX")));
    assert!(report.errors.iter().any(|e| e.contains("ECRE_99")));
    assert!(report.errors.iter().any(|e| e.contains("R3")));
    assert!(report.errors.iter().any(|e| e.contains("NO-SUCH-PART")));
}
