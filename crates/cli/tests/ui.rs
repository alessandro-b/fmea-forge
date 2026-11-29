//! Local web UI: server bound to 127.0.0.1 on an ephemeral port, all
//! endpoints exercised against a real project database.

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
fn ui_serves_dashboard_and_api() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("demo.db");
    cli::fmea_cmd::project_init(&db, "UI demo", "open").unwrap();
    cli::fmea_cmd::project_import(
        &db,
        Some(&fixture("small.csv")),
        Some(&profile()),
        Some(&fixture("small-fmea-fmeda.yaml")),
    )
    .unwrap();

    let server = cli::ui::start(db.clone(), 0).unwrap();
    let base = format!("http://127.0.0.1:{}", server.port);

    // Index page is the embedded frontend (no CDN anywhere in it).
    let html = ureq::get(&base).call().unwrap().into_string().unwrap();
    assert!(html.contains("fmea-forge"));
    assert!(!html.contains("http://cdn") && !html.contains("https://"));

    // Before compute: project known, no lambda rows yet.
    let project: serde_json::Value = ureq::get(&format!("{base}/api/project"))
        .call()
        .unwrap()
        .into_json()
        .unwrap();
    assert_eq!(project["name"], "UI demo");
    assert_eq!(project["has_fmea"], true);
    let lambda: serde_json::Value = ureq::get(&format!("{base}/api/lambda"))
        .call()
        .unwrap()
        .into_json()
        .unwrap();
    assert_eq!(lambda.as_array().unwrap().len(), 0);

    // Compute through the API.
    let compute: serde_json::Value = ureq::post(&format!("{base}/api/compute"))
        .call()
        .unwrap()
        .into_json()
        .unwrap();
    assert!(compute["summary"].as_str().unwrap().contains("FMEDA"));

    // Now everything is populated.
    let lambda: serde_json::Value = ureq::get(&format!("{base}/api/lambda"))
        .call()
        .unwrap()
        .into_json()
        .unwrap();
    assert_eq!(lambda.as_array().unwrap().len(), 9);
    let fmea: serde_json::Value = ureq::get(&format!("{base}/api/fmea"))
        .call()
        .unwrap()
        .into_json()
        .unwrap();
    assert_eq!(fmea["causes"].as_array().unwrap().len(), 6);
    assert!(fmea["causes"][0]["rpn"].as_u64().is_some());
    let fmeda: serde_json::Value = ureq::get(&format!("{base}/api/fmeda"))
        .call()
        .unwrap()
        .into_json()
        .unwrap();
    assert!(fmeda["values"]["spfm"].as_f64().unwrap() > 0.9);
    assert_eq!(fmeda["targets"]["asil"], "B");

    // Export through the API writes the workbook next to the db.
    let export: serde_json::Value = ureq::post(&format!("{base}/api/export"))
        .send_string("{}")
        .unwrap()
        .into_json()
        .unwrap();
    assert!(Path::new(export["path"].as_str().unwrap()).exists());

    // Editing through the API: raise D on one cause and S on its mode,
    // clear an FMEDA classification — the pipeline recomputes and both the
    // results and the stored YAML document change.
    let cause_before = fmea["causes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == "CTRL.F2.M1.C2")
        .unwrap()
        .clone();
    let old_rpn = cause_before["rpn"].as_u64().unwrap();
    let edit: serde_json::Value = ureq::post(&format!("{base}/api/edit"))
        .send_json(serde_json::json!({
            "modes": [{"id": "CTRL.F2.M1", "severity": 9}],
            "causes": [
                {"id": "CTRL.F2.M1.C2", "detection": 10},
                {"id": "PSU.F1.M2.C1", "fmeda": null}
            ]
        }))
        .unwrap()
        .into_json()
        .unwrap();
    assert_eq!(edit["changed"], 3);
    let fmea2: serde_json::Value = ureq::get(&format!("{base}/api/fmea"))
        .call()
        .unwrap()
        .into_json()
        .unwrap();
    let cause_after = fmea2["causes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == "CTRL.F2.M1.C2")
        .unwrap();
    assert_eq!(cause_after["severity"], 9);
    assert_eq!(cause_after["detection"], 10);
    assert_eq!(
        cause_after["rpn"].as_u64().unwrap(),
        9 * 10 * cause_after["occurrence"].as_u64().unwrap()
    );
    assert!(cause_after["rpn"].as_u64().unwrap() > old_rpn);
    let cleared = fmea2["causes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == "PSU.F1.M2.C1")
        .unwrap();
    assert!(cleared["fmeda"].is_null());
    // The stored YAML document (source of truth) carries the change.
    let store = storage::Store::open(&db).unwrap();
    let yaml = store
        .document(storage::DocumentKind::FmeaYaml)
        .unwrap()
        .unwrap();
    assert!(yaml.contains("severity: 9"));
    drop(store);

    // Bad edits are rejected without partial application.
    let err = ureq::post(&format!("{base}/api/edit"))
        .send_json(serde_json::json!({"causes": [{"id": "nope", "detection": 5}]}));
    assert!(matches!(err, Err(ureq::Error::Status(500, _))));
    let err = ureq::post(&format!("{base}/api/edit"))
        .send_json(serde_json::json!({"causes": [{"id": "CTRL.F2.M1.C2", "detection": 42}]}));
    assert!(matches!(err, Err(ureq::Error::Status(500, _))));

    // Unknown routes are 404, not a hang.
    let err = ureq::get(&format!("{base}/api/nope")).call();
    assert!(matches!(err, Err(ureq::Error::Status(404, _))));

    server.stop();
}

/// Full input flow through the API on a FRESH database: init, upload the
/// three documents, validate, compute — the browser-only path.
#[test]
fn ui_demo_project_one_click() {
    let dir = tempfile::tempdir().unwrap();
    let server = cli::ui::start(dir.path().join("demo.db"), 0).unwrap();
    let base = format!("http://127.0.0.1:{}", server.port);
    let demo: serde_json::Value = ureq::post(&format!("{base}/api/demo"))
        .call()
        .unwrap()
        .into_json()
        .unwrap();
    assert!(demo["summary"].as_str().unwrap().contains("9 causes"));
    let lambda: serde_json::Value = ureq::get(&format!("{base}/api/lambda"))
        .call()
        .unwrap()
        .into_json()
        .unwrap();
    assert_eq!(lambda.as_array().unwrap().len(), 7);
    let fmeda: serde_json::Value = ureq::get(&format!("{base}/api/fmeda"))
        .call()
        .unwrap()
        .into_json()
        .unwrap();
    assert_eq!(fmeda["targets"]["asil"], "B");
    server.stop();
}

#[test]
fn ui_input_flow_on_fresh_db() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("fresh.db");
    let server = cli::ui::start(db.clone(), 0).unwrap();
    let base = format!("http://127.0.0.1:{}", server.port);

    // Fresh db: no name, nothing imported.
    let inputs: serde_json::Value = ureq::get(&format!("{base}/api/inputs"))
        .call()
        .unwrap()
        .into_json()
        .unwrap();
    assert!(inputs["name"].is_null());
    assert!(inputs["bom"].is_null());

    // Init the project.
    let r: serde_json::Value = ureq::post(&format!("{base}/api/project/init"))
        .send_json(serde_json::json!({"name": "From browser", "confidentiality": "open"}))
        .unwrap()
        .into_json()
        .unwrap();
    assert_eq!(r["ok"], true);

    // Upload profile then BOM then FMEA (contents, as the file picker does).
    let read = |p: &std::path::Path| std::fs::read_to_string(p).unwrap();
    for (kind, path) in [
        ("profile", profile()),
        ("bom", fixture("small.csv")),
        ("fmea", fixture("small-fmea-fmeda.yaml")),
    ] {
        let r: serde_json::Value = ureq::post(&format!("{base}/api/import"))
            .send_json(serde_json::json!({"kind": kind, "content": read(&path)}))
            .unwrap()
            .into_json()
            .unwrap();
        assert_eq!(r["ok"], true, "{kind}");
    }

    // A broken BOM upload is rejected and does NOT replace the stored one.
    let err = ureq::post(&format!("{base}/api/import")).send_json(serde_json::json!({
        "kind": "bom",
        "content": "reference,family
R1,ECXX
"
    }));
    assert!(matches!(err, Err(ureq::Error::Status(500, _))));
    let inputs: serde_json::Value = ureq::get(&format!("{base}/api/inputs"))
        .call()
        .unwrap()
        .into_json()
        .unwrap();
    assert_eq!(
        inputs["bom"]["lines"], 9,
        "stored BOM untouched by the bad upload"
    );
    assert_eq!(inputs["profile"]["phases"], 12);
    assert_eq!(inputs["fmea"]["causes"], 6);

    // Validate: clean.
    let v: serde_json::Value = ureq::post(&format!("{base}/api/validate"))
        .call()
        .unwrap()
        .into_json()
        .unwrap();
    assert_eq!(v["errors"].as_array().unwrap().len(), 0, "{v}");
    assert_eq!(v["components"], 9);

    // Compute end-to-end.
    let c: serde_json::Value = ureq::post(&format!("{base}/api/compute"))
        .call()
        .unwrap()
        .into_json()
        .unwrap();
    assert!(c["summary"].as_str().unwrap().contains("FMEDA"));

    server.stop();
}

/// Profile editor round-trip and the FMEA builder flow, entirely through
/// the API on a fresh database (the browser-only path of UI v4).
#[test]
fn ui_profile_editor_and_builder_flow() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("built.db");
    let server = cli::ui::start(db.clone(), 0).unwrap();
    let base = format!("http://127.0.0.1:{}", server.port);
    let read = |p: &std::path::Path| std::fs::read_to_string(p).unwrap();

    ureq::post(&format!("{base}/api/project/init"))
        .send_json(serde_json::json!({"name": "Built in browser"}))
        .unwrap();

    // Profile: GET (null on fresh), POST an edited wire JSON, GET it back.
    let p: serde_json::Value = ureq::get(&format!("{base}/api/profile"))
        .call()
        .unwrap()
        .into_json()
        .unwrap();
    assert!(p.is_null());
    let wire = serde_json::json!({
        "schema": "mission-profile/v1",
        "name": "Editor profile",
        "process": {"pi_process": 4.0},
        "phases": [
            {"name": "On", "on_off": "ON", "calendar_time_h": 4000.0,
             "ambient_temperature_c": 35.0,
             "thermal_cycling": {"delta_t_c": 20.0, "cycle_duration_h": 6.0,
                                  "cycles_per_phase": 400.0, "t_max_cycling_c": 45.0},
             "relative_humidity_pct": 60.0, "random_vibration_grms": 1.0,
             "saline_pollution": "Low", "environmental_pollution": "Moderate",
             "application_pollution": "Low", "protection_level": "Non hermetic"},
            {"name": "Off", "on_off": "OFF", "calendar_time_h": 4760.0,
             "ambient_temperature_c": 15.0,
             "thermal_cycling": {"delta_t_c": 5.0, "cycle_duration_h": 12.0,
                                  "cycles_per_phase": 300.0, "t_max_cycling_c": 20.0},
             "relative_humidity_pct": 70.0, "random_vibration_grms": 0.2,
             "saline_pollution": "Low", "environmental_pollution": "Low",
             "application_pollution": "Low", "protection_level": "Non hermetic"}
        ],
        "pi_application": {"method": "imposed", "values": [2.0, 1.0]},
        "pi_ruggedising": {"method": "imposed", "value": 1.7}
    });
    let r: serde_json::Value = ureq::post(&format!("{base}/api/profile"))
        .send_json(wire.clone())
        .unwrap()
        .into_json()
        .unwrap();
    assert_eq!(r["phases"], 2);
    let back: serde_json::Value = ureq::get(&format!("{base}/api/profile"))
        .call()
        .unwrap()
        .into_json()
        .unwrap();
    assert_eq!(back["phases"][0]["ambient_temperature_c"], 35.0);

    // A profile violating the engine domains is rejected (T > 125 C).
    let mut bad = wire.clone();
    bad["phases"][0]["ambient_temperature_c"] = serde_json::json!(300.0);
    assert!(matches!(
        ureq::post(&format!("{base}/api/profile")).send_json(bad),
        Err(ureq::Error::Status(500, _))
    ));

    // BOM in (uniform per-phase values, so it fits the 2-phase profile);
    // the builder needs the reference list.
    let _ = read; // fixtures with 12-phase lists don't fit this profile
    let bom_csv = "reference,family,subtype,appendix,placement,quantity,qa_manufacturer,qa_component,ra_component,epsilon,pins,elements,network_size,layers,connections,contacts,mating_cycles_per_year,t_max_manufacturer_c,n_dt,n_st,switch_type,pi_process_asic,rise_c,p_ratio,v_ratio,i_ratio,u_ratio,manoeuvres_per_hour,i_out_ratio
R1,ECRE,ECRE_06,,digital-non-interface,2,,,,,,,,,,,,,,,,,,0.3,,,,,
C2,ECAC,ECAC_02,,analog-power-interface,1,,,,,,,,,,,,,,,,,,,0.22,,,,
";
    ureq::post(&format!("{base}/api/import"))
        .send_json(serde_json::json!({"kind": "bom", "content": bom_csv}))
        .unwrap();
    let bom: serde_json::Value = ureq::get(&format!("{base}/api/bom"))
        .call()
        .unwrap()
        .into_json()
        .unwrap();
    assert_eq!(bom.as_array().unwrap().len(), 2);

    // Builder: start from the default skeleton, add block/function/mode and
    // catalogue-style causes, save, recompute.
    let mut def: serde_json::Value = ureq::get(&format!("{base}/api/fmea/definition"))
        .call()
        .unwrap()
        .into_json()
        .unwrap();
    assert_eq!(def["causes"].as_array().unwrap().len(), 0);
    def["blocks"] = serde_json::json!([{"id": "B-psu", "name": "Power supply", "description": ""}]);
    def["functions"] =
        serde_json::json!([{"id": "B-psu.F-5v", "block_id": "B-psu", "name": "Provide 5V"}]);
    def["failure_modes"] = serde_json::json!([{
        "id": "B-psu.F-5v.M-loss", "function_id": "B-psu.F-5v",
        "name": "Loss of 5V", "effect": "System dead", "severity": 8}]);
    let catalogue: serde_json::Value = ureq::get(&format!("{base}/api/catalogue"))
        .call()
        .unwrap()
        .into_json()
        .unwrap();
    let alu = catalogue["families"]["ECAC"].as_array().unwrap();
    let causes: Vec<serde_json::Value> = alu.iter().map(|m| serde_json::json!({
        "id": format!("B-psu.F-5v.M-loss.C-C2-{}", m["mode"].as_str().unwrap().replace(' ', "-")),
        "mode_id": "B-psu.F-5v.M-loss",
        "name": format!("C2 {}", m["mode"].as_str().unwrap()),
        "components": [{"reference": "C2", "share": m["share"]}],
        "prevention_control": "", "detection_control": "", "detection": 5,
        "provenance": "Human", "fmeda": null
    })).collect();
    def["causes"] = serde_json::json!(causes);
    let saved: serde_json::Value = ureq::post(&format!("{base}/api/fmea/definition"))
        .send_json(def.clone())
        .unwrap()
        .into_json()
        .unwrap();
    assert_eq!(saved["causes"], 3);

    // Dangling reference is rejected before anything is stored.
    def["causes"][0]["components"][0]["reference"] = serde_json::json!("GHOST");
    assert!(matches!(
        ureq::post(&format!("{base}/api/fmea/definition")).send_json(def),
        Err(ureq::Error::Status(500, _))
    ));

    // The saved structure computes end to end with the edited profile.
    let c: serde_json::Value = match ureq::post(&format!("{base}/api/compute")).call() {
        Ok(r) => r.into_json().unwrap(),
        Err(ureq::Error::Status(code, resp)) => {
            panic!("compute {code}: {}", resp.into_string().unwrap_or_default())
        }
        Err(e) => panic!("compute transport: {e}"),
    };
    assert!(c["summary"].as_str().unwrap().contains("3 causes"));

    // FMEDA is OFF until a cause is classified…
    let off: serde_json::Value = ureq::get(&format!("{base}/api/fmeda"))
        .call()
        .unwrap()
        .into_json()
        .unwrap();
    assert!(off.is_null());

    // …and the FMEDA tab enables it exactly as the UI does: re-POST the
    // definition with a classification and the config, then recompute.
    let mut def: serde_json::Value = ureq::get(&format!("{base}/api/fmea/definition"))
        .call()
        .unwrap()
        .into_json()
        .unwrap();
    def["fmeda"] = serde_json::json!({"asil": "B", "lifetime_hours": 131400.0, "dual_points": []});
    def["causes"][0]["fmeda"] =
        serde_json::json!({"classification": "DU", "coverage": null, "mechanism": ""});
    ureq::post(&format!("{base}/api/fmea/definition"))
        .send_json(def)
        .unwrap();
    ureq::post(&format!("{base}/api/compute")).call().unwrap();
    let on: serde_json::Value = ureq::get(&format!("{base}/api/fmeda"))
        .call()
        .unwrap()
        .into_json()
        .unwrap();
    assert_eq!(on["targets"]["asil"], "B");
    assert!(on["values"]["spfm"].as_f64().unwrap() < 1.0);

    // Whole-project bundle: export from this server, open into a fresh
    // database on another server, and the project computes identically.
    let bundle: serde_json::Value = ureq::get(&format!("{base}/api/bundle"))
        .call()
        .unwrap()
        .into_json()
        .unwrap();
    assert_eq!(bundle["format"], "fmea-forge-bundle/v1");
    assert_eq!(bundle["name"], "Built in browser");
    let dir2 = tempfile::tempdir().unwrap();
    let server2 = cli::ui::start(dir2.path().join("restored.db"), 0).unwrap();
    let base2 = format!("http://127.0.0.1:{}", server2.port);
    let r: serde_json::Value = ureq::post(&format!("{base2}/api/bundle"))
        .send_json(bundle)
        .unwrap()
        .into_json()
        .unwrap();
    assert_eq!(r["loaded"].as_array().unwrap().len(), 3);
    let c2: serde_json::Value = ureq::post(&format!("{base2}/api/compute"))
        .call()
        .unwrap()
        .into_json()
        .unwrap();
    assert!(c2["summary"].as_str().unwrap().contains("3 causes"));
    // Garbage is refused with a clear reason.
    assert!(matches!(
        ureq::post(&format!("{base2}/api/bundle")).send_json(serde_json::json!({"x": 1})),
        Err(ureq::Error::Status(500, _))
    ));
    server2.stop();

    server.stop();
}
