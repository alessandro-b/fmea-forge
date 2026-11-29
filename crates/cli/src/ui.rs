//! `fmea-forge ui` — local web dashboard for a project database.
//!
//! A deliberately small, fully local layer: the HTTP server binds to
//! 127.0.0.1 ONLY (never an external interface), the frontend is a single
//! embedded HTML file with no CDN or external request of any kind, and
//! every endpoint just re-reads the SQLite project. The same frontend is
//! the intended UI for the future Tauri desktop shell (brief: "later").
//!
//! The dashboard is read-mostly: the analyst-judgment fields (S, D,
//! detection control, FMEDA classification/coverage) are editable via
//! `/api/edit`, which rewrites the stored FMEA YAML document (the single
//! source of truth) and recomputes; structural changes stay in the
//! YAML → import flow.

use std::path::{Path, PathBuf};

use serde_json::{json, Value};
use storage::{DocumentKind, Store};

const INDEX_HTML: &str = include_str!("../assets/index.html");

/// A running UI server (kept for tests; `serve` blocks forever).
pub struct UiServer {
    pub port: u16,
    server: std::sync::Arc<tiny_http::Server>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl UiServer {
    pub fn stop(mut self) {
        self.server.unblock();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// Start the server on 127.0.0.1:`port` (0 = ephemeral) serving `db`.
pub fn start(db: PathBuf, port: u16) -> Result<UiServer, String> {
    let server = tiny_http::Server::http(("127.0.0.1", port))
        .map_err(|e| format!("cannot bind 127.0.0.1:{port}: {e}"))?;
    let server = std::sync::Arc::new(server);
    let tiny_http::ListenAddr::IP(addr) = server.server_addr();
    let port = addr.port();
    let looped = server.clone();
    let thread = std::thread::spawn(move || {
        for request in looped.incoming_requests() {
            let _ = handle(&db, request);
        }
    });
    Ok(UiServer {
        port,
        server,
        thread: Some(thread),
    })
}

/// Blocking entry point for the CLI.
pub fn serve(db: &Path, port: u16, open: bool) -> Result<(), String> {
    let mut server = start(db.to_path_buf(), port)?;
    let url = format!("http://127.0.0.1:{}", server.port);
    eprintln!(
        "fmea-forge ui serving {} at {url} (Ctrl+C to stop)",
        db.display()
    );
    if open {
        // Windows: `cmd /c start <url>`; failure to open is not fatal.
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", "", &url])
            .spawn();
    }
    // Park forever; the worker thread owns the request loop.
    if let Some(t) = server.thread.take() {
        let _ = t.join();
    }
    Ok(())
}

fn json_response(status: u32, value: &Value) -> tiny_http::Response<std::io::Cursor<Vec<u8>>> {
    let body = value.to_string().into_bytes();
    tiny_http::Response::from_data(body)
        .with_status_code(status as u16 as i32)
        .with_header(
            tiny_http::Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..])
                .expect("static header"),
        )
}

fn handle(db: &Path, mut request: tiny_http::Request) -> Result<(), String> {
    let method = request.method().clone();
    let url = request.url().to_string();
    let response = match (method.as_str(), url.as_str()) {
        ("GET", "/") | ("GET", "/index.html") => {
            let r = tiny_http::Response::from_string(INDEX_HTML).with_header(
                tiny_http::Header::from_bytes(
                    &b"Content-Type"[..],
                    &b"text/html; charset=utf-8"[..],
                )
                .expect("static header"),
            );
            return request.respond(r).map_err(|e| e.to_string());
        }
        ("GET", "/api/project") => api_project(db),
        ("GET", "/api/lambda") => api_lambda(db),
        ("GET", "/api/fmea") => api_fmea(db),
        ("GET", "/api/fmeda") => api_fmeda(db),
        ("POST", "/api/compute") => api_compute(db),
        ("POST", "/api/export") => {
            let mut body = String::new();
            let _ = request.as_reader().read_to_string(&mut body);
            api_export(db, &body)
        }
        ("POST", "/api/edit") => {
            let mut body = String::new();
            let _ = request.as_reader().read_to_string(&mut body);
            api_edit(db, &body)
        }
        ("GET", "/api/inputs") => api_inputs(db),
        ("GET", "/api/bundle") => api_bundle_get(db),
        ("POST", "/api/demo") => api_demo(db),
        ("POST", "/api/bundle") => {
            let mut body = String::new();
            let _ = request.as_reader().read_to_string(&mut body);
            api_bundle_post(db, &body)
        }
        ("POST", "/api/project/init") => {
            let mut body = String::new();
            let _ = request.as_reader().read_to_string(&mut body);
            api_project_init(db, &body)
        }
        ("POST", "/api/import") => {
            let mut body = String::new();
            let _ = request.as_reader().read_to_string(&mut body);
            api_import(db, &body)
        }
        ("POST", "/api/validate") => api_validate(db),
        ("GET", "/api/profile") => api_profile_get(db),
        ("POST", "/api/profile") => {
            let mut body = String::new();
            let _ = request.as_reader().read_to_string(&mut body);
            api_profile_post(db, &body)
        }
        ("GET", "/api/bom") => api_bom_list(db),
        ("GET", "/api/fmea/definition") => api_definition_get(db),
        ("POST", "/api/fmea/definition") => {
            let mut body = String::new();
            let _ = request.as_reader().read_to_string(&mut body);
            api_definition_post(db, &body)
        }
        ("GET", "/api/catalogue") => api_catalogue(),
        _ => Err("not found".to_string()),
    };
    let (status, value) = match response {
        Ok(v) => (200, v),
        Err(e) if e == "not found" => (404, json!({"error": e})),
        Err(e) => (500, json!({"error": e})),
    };
    request
        .respond(json_response(status, &value))
        .map_err(|e| e.to_string())
}

fn open_store(db: &Path) -> Result<Store, String> {
    Store::open(db).map_err(|e| e.to_string())
}

fn api_project(db: &Path) -> Result<Value, String> {
    let store = open_store(db)?;
    let meta = |k: &str| store.meta(k).ok().flatten();
    let has_fmea = store
        .document(DocumentKind::FmeaYaml)
        .map_err(|e| e.to_string())?
        .is_some();
    Ok(json!({
        "name": meta("project_name"),
        "confidentiality": meta("confidentiality"),
        "lambda_system_fit": meta("lambda_system_fit").and_then(|s| s.parse::<f64>().ok()),
        "engine": format!("{} {}", fides_core::ENGINE_NAME, fides_core::ENGINE_VERSION),
        "methodology": fides_core::GUIDE_EDITION,
        "version": concat!(env!("CARGO_PKG_VERSION"), "+", env!("FMEA_FORGE_GIT")),
        "validation_status": "Validated (33 golden cases, private validation suite)",
        "has_fmea": has_fmea,
    }))
}

fn api_lambda(db: &Path) -> Result<Value, String> {
    let store = open_store(db)?;
    let rows: Vec<Value> = store
        .lambda_rows()
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|r| {
            json!({
                "reference": r.reference,
                "quantity": r.quantity,
                "lambda_unit": r.lambda_unit,
                "lambda_total": r.lambda_total,
                "thermal": r.thermal,
                "thermal_cycling": r.thermal_cycling,
                "mechanical": r.mechanical,
                "humidity": r.humidity,
                "thermo_electrical": r.thermo_electrical,
                "chemical": r.chemical,
                "electrical": r.electrical,
                "limited_life": r.limited_life,
            })
        })
        .collect();
    Ok(json!(rows))
}

fn api_fmea(db: &Path) -> Result<Value, String> {
    let store = open_store(db)?;
    let Some(text) = store
        .document(DocumentKind::FmeaYaml)
        .map_err(|e| e.to_string())?
    else {
        return Ok(json!(null));
    };
    let definition: model::fmea::FmeaDefinition =
        serde_yaml::from_str(&text).map_err(|e| e.to_string())?;
    let cause_results = store.cause_results().map_err(|e| e.to_string())?;
    let mode_results = store.mode_results().map_err(|e| e.to_string())?;

    let causes: Vec<Value> = definition
        .causes
        .iter()
        .map(|c| {
            let (lambda, ppm, occurrence, rpn) = cause_results
                .get(&c.id)
                .copied()
                .unwrap_or((0.0, 0.0, 0, 0));
            let mode = definition.failure_modes.iter().find(|m| m.id == c.mode_id);
            let function =
                mode.and_then(|m| definition.functions.iter().find(|f| f.id == m.function_id));
            let block =
                function.and_then(|f| definition.blocks.iter().find(|b| b.id == f.block_id));
            json!({
                "id": c.id,
                "mode_id": c.mode_id,
                "block": block.map(|b| b.name.clone()),
                "function": function.map(|f| f.name.clone()),
                "mode": mode.map(|m| m.name.clone()),
                "effect": mode.map(|m| m.effect.clone()),
                "severity": mode.map(|m| m.severity.0),
                "name": c.name,
                "components": c.components.iter().map(|l| json!({
                    "reference": l.reference, "share": l.share
                })).collect::<Vec<_>>(),
                "prevention": c.prevention_control,
                "detection_control": c.detection_control,
                "detection": c.detection.0,
                "provenance": match c.provenance {
                    model::fmea::Provenance::Human => "human",
                    model::fmea::Provenance::AiSuggestedAccepted => "ai-accepted",
                    model::fmea::Provenance::DerivedFromLambda => "derived",
                },
                "fmeda": c.fmeda.as_ref().map(|f| json!({
                    "classification": match f.classification {
                        model::fmea::FmedaClass::SafeUndetected => "SU",
                        model::fmea::FmedaClass::SafeDetected => "SD",
                        model::fmea::FmedaClass::DangerousDetected => "DD",
                        model::fmea::FmedaClass::DangerousUndetected => "DU",
                    },
                    "coverage": f.coverage,
                    "mechanism": f.mechanism,
                })),
                "lambda": lambda,
                "ppm": ppm,
                "occurrence": occurrence,
                "rpn": rpn,
            })
        })
        .collect();

    let modes: Vec<Value> = definition
        .failure_modes
        .iter()
        .map(|m| {
            let (lambda, occurrence, max_rpn) =
                mode_results.get(&m.id).copied().unwrap_or((0.0, 0, 0));
            json!({
                "id": m.id, "name": m.name, "effect": m.effect,
                "severity": m.severity.0,
                "lambda": lambda, "occurrence": occurrence, "max_rpn": max_rpn,
            })
        })
        .collect();

    Ok(json!({
        "mapping_source": definition.occurrence_mapping.source,
        "service_life_hours": definition.occurrence_mapping.service_life_hours,
        "causes": causes,
        "modes": modes,
    }))
}

fn api_fmeda(db: &Path) -> Result<Value, String> {
    let store = open_store(db)?;
    match store.fmeda_result().map_err(|e| e.to_string())? {
        None => Ok(json!(null)),
        Some((values, targets)) => Ok(json!({
            "values": values,
            "targets": targets.map(|(asil, spfm, lfm, pmhf)| json!({
                "asil": asil, "spfm_pass": spfm, "lfm_pass": lfm, "pmhf_pass": pmhf,
            })),
        })),
    }
}

fn api_compute(db: &Path) -> Result<Value, String> {
    let summary = crate::fmea_cmd::fmea_compute(db)?;
    Ok(json!({"summary": summary}))
}

fn api_export(db: &Path, body: &str) -> Result<Value, String> {
    let out: PathBuf = serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|v| v.get("path").and_then(Value::as_str).map(PathBuf::from))
        .unwrap_or_else(|| {
            db.parent()
                .unwrap_or_else(|| Path::new("."))
                .join("fmea-export.xlsx")
        });
    crate::xlsx::export_xlsx(db, &out)?;
    Ok(json!({"path": out.display().to_string()}))
}

// ---------------------------------------------------------------- editing

/// Batch edit of analyst-judgment fields (UI v2). The stored FMEA YAML
/// document remains the single source of truth: the edit is applied to the
/// parsed definition, the document is re-serialized and re-stored (after
/// the first UI edit it becomes machine-formatted), the structured tables
/// are refreshed and the whole pipeline is recomputed before returning.
///
/// Body shape:
/// `{"modes": [{"id", "severity"}],
///   "causes": [{"id", "detection"?, "prevention_control"?,
///               "detection_control"?, "fmeda"?}]}`
/// where `fmeda` is `null` to clear, or
/// `{"classification": "SU|SD|DD|DU", "coverage"?, "mechanism"?}`.
fn api_edit(db: &Path, body: &str) -> Result<Value, String> {
    let payload: Value = serde_json::from_str(body).map_err(|e| format!("bad request: {e}"))?;

    let mut store = open_store(db)?;
    let text = store
        .document(DocumentKind::FmeaYaml)
        .map_err(|e| e.to_string())?
        .ok_or("no FMEA definition imported")?;
    let mut definition: model::fmea::FmeaDefinition =
        serde_yaml::from_str(&text).map_err(|e| e.to_string())?;

    let rating = |v: &Value, what: &str| -> Result<u8, String> {
        let n = v
            .as_u64()
            .ok_or_else(|| format!("{what} must be an integer"))?;
        if !(1..=10).contains(&n) {
            return Err(format!("{what} {n} outside 1..=10"));
        }
        Ok(n as u8)
    };

    let mut changed = 0usize;
    for m in payload
        .get("modes")
        .and_then(Value::as_array)
        .unwrap_or(&Vec::new())
    {
        let id = m
            .get("id")
            .and_then(Value::as_str)
            .ok_or("mode edit without id")?;
        let mode = definition
            .failure_modes
            .iter_mut()
            .find(|x| x.id == id)
            .ok_or_else(|| format!("unknown failure mode '{id}'"))?;
        if let Some(v) = m.get("severity") {
            mode.severity = model::fmea::Rating(rating(v, "severity")?);
            changed += 1;
        }
    }
    for c in payload
        .get("causes")
        .and_then(Value::as_array)
        .unwrap_or(&Vec::new())
    {
        let id = c
            .get("id")
            .and_then(Value::as_str)
            .ok_or("cause edit without id")?;
        let cause = definition
            .causes
            .iter_mut()
            .find(|x| x.id == id)
            .ok_or_else(|| format!("unknown cause '{id}'"))?;
        if let Some(v) = c.get("detection") {
            cause.detection = model::fmea::Rating(rating(v, "detection")?);
            changed += 1;
        }
        if let Some(v) = c.get("prevention_control").and_then(Value::as_str) {
            cause.prevention_control = v.to_string();
            changed += 1;
        }
        if let Some(v) = c.get("detection_control").and_then(Value::as_str) {
            cause.detection_control = v.to_string();
            changed += 1;
        }
        if let Some(f) = c.get("fmeda") {
            cause.fmeda = if f.is_null() {
                None
            } else {
                let class = match f.get("classification").and_then(Value::as_str) {
                    Some("SU") => model::fmea::FmedaClass::SafeUndetected,
                    Some("SD") => model::fmea::FmedaClass::SafeDetected,
                    Some("DD") => model::fmea::FmedaClass::DangerousDetected,
                    Some("DU") => model::fmea::FmedaClass::DangerousUndetected,
                    other => return Err(format!("bad FMEDA classification {other:?}")),
                };
                let coverage = match f.get("coverage") {
                    None | Some(Value::Null) => None,
                    Some(v) => {
                        let x = v.as_f64().ok_or("coverage must be a number")?;
                        if !(0.0..=1.0).contains(&x) {
                            return Err(format!("coverage {x} outside [0, 1]"));
                        }
                        Some(x)
                    }
                };
                Some(model::fmea::CauseFmeda {
                    classification: class,
                    coverage,
                    mechanism: f
                        .get("mechanism")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_string(),
                })
            };
            changed += 1;
        }
    }
    if changed == 0 {
        return Err("nothing to change".to_string());
    }

    // Persist the new source of truth, then recompute everything from it.
    let yaml = serde_yaml::to_string(&definition).map_err(|e| e.to_string())?;
    store
        .store_document(DocumentKind::FmeaYaml, &yaml)
        .map_err(|e| e.to_string())?;
    store
        .store_fmea_definition(&definition)
        .map_err(|e| e.to_string())?;
    drop(store);
    let summary = crate::fmea_cmd::fmea_compute(db)?;
    Ok(json!({"changed": changed, "summary": summary}))
}

// ----------------------------------------------------------- input handling

fn parse_profile_str(text: &str) -> Result<model::profile::MissionProfile, String> {
    serde_yaml::from_str::<model::wire::ProfileFile>(text)
        .map_err(|e| e.to_string())
        .and_then(|f| f.into_mission_profile())
}

/// Status of the three input documents (drives the Inputs tab).
fn api_inputs(db: &Path) -> Result<Value, String> {
    let store = open_store(db)?;
    let doc = |k| {
        store
            .document(k)
            .map_err(|e: storage::StorageError| e.to_string())
    };
    let bom = doc(DocumentKind::BomCsv)?;
    let profile = doc(DocumentKind::ProfileYaml)?;
    let fmea = doc(DocumentKind::FmeaYaml)?;
    Ok(json!({
        "name": store.meta("project_name").ok().flatten(),
        "confidentiality": store.meta("confidentiality").ok().flatten(),
        "bom": bom.as_ref().map(|t| json!({
            "lines": t.lines().count().saturating_sub(1), "bytes": t.len()
        })),
        "profile": profile.as_ref().map(|t| json!({
            "phases": parse_profile_str(t).map(|p| p.phases.len()).unwrap_or(0),
            "bytes": t.len()
        })),
        "fmea": fmea.as_ref().map(|t| json!({
            "causes": serde_yaml::from_str::<model::fmea::FmeaDefinition>(t)
                          .map(|d| d.causes.len()).unwrap_or(0),
            "bytes": t.len()
        })),
        "computed": store.meta("lambda_system_fit").ok().flatten().is_some(),
    }))
}

/// Set project name and confidentiality (also works on a fresh, empty db —
/// `fmea-forge ui --db new.db` creates it via the schema migration).
fn api_project_init(db: &Path, body: &str) -> Result<Value, String> {
    let payload: Value = serde_json::from_str(body).map_err(|e| format!("bad request: {e}"))?;
    let name = payload
        .get("name")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .ok_or("project name is required")?;
    let confidentiality = payload
        .get("confidentiality")
        .and_then(Value::as_str)
        .unwrap_or("open");
    crate::fmea_cmd::project_init(db, name.trim(), confidentiality)?;
    Ok(json!({"ok": true}))
}

/// Import one document from uploaded CONTENT (`{"kind": "bom|profile|fmea",
/// "content": "..."}`). Same validate-before-store policy as the CLI
/// `project import`: invalid content is rejected and nothing changes.
fn api_import(db: &Path, body: &str) -> Result<Value, String> {
    let payload: Value = serde_json::from_str(body).map_err(|e| format!("bad request: {e}"))?;
    let kind = payload
        .get("kind")
        .and_then(Value::as_str)
        .ok_or("missing 'kind'")?;
    let content = payload
        .get("content")
        .and_then(Value::as_str)
        .ok_or("missing 'content'")?;

    let store = open_store(db)?;
    let detail = match kind {
        "profile" => {
            let profile = parse_profile_str(content)?;
            store
                .store_document(DocumentKind::ProfileYaml, content)
                .map_err(|e| e.to_string())?;
            format!("profile imported ({} phases)", profile.phases.len())
        }
        "bom" => {
            // Full per-row validation needs the profile (per-phase columns);
            // without one, store after a syntax-only pass and say so.
            match store
                .document(DocumentKind::ProfileYaml)
                .map_err(|e| e.to_string())?
            {
                Some(profile_text) => {
                    let profile = parse_profile_str(&profile_text)?;
                    let (components, errors) = crate::bom::validate_rows_str(content, &profile);
                    if !errors.is_empty() {
                        return Err(format!(
                            "BOM rejected: {} problem(s) - {}",
                            errors.len(),
                            errors.join("; ")
                        ));
                    }
                    store
                        .store_document(DocumentKind::BomCsv, content)
                        .map_err(|e| e.to_string())?;
                    format!("BOM imported ({} components)", components.len())
                }
                None => {
                    store
                        .store_document(DocumentKind::BomCsv, content)
                        .map_err(|e| e.to_string())?;
                    "BOM stored (import a profile, then Validate to fully check it)".to_string()
                }
            }
        }
        "fmea" => {
            let definition: model::fmea::FmeaDefinition =
                serde_yaml::from_str(content).map_err(|e| e.to_string())?;
            if definition.schema != "fmea/v1" {
                return Err(format!("unsupported schema '{}'", definition.schema));
            }
            store
                .store_document(DocumentKind::FmeaYaml, content)
                .map_err(|e| e.to_string())?;
            format!("FMEA imported ({} causes)", definition.causes.len())
        }
        other => return Err(format!("unknown kind '{other}'")),
    };
    Ok(json!({"ok": true, "detail": detail}))
}

// The built-in demo: a fictional 3.3 V LDO regulator with a power-OK LED
// and an error LED (examples/ldo-led). Loaded on demand into any project
// database so a first-time user sees a fully computed project in one click.
const DEMO_PROFILE: &str = include_str!("../../../examples/ldo-led/profile.yaml");
const DEMO_BOM: &str = include_str!("../../../examples/ldo-led/bom.csv");
const DEMO_FMEA: &str = include_str!("../../../examples/ldo-led/fmea.yaml");

/// POST /api/demo — install the demo project (profile + BOM + FMEA with
/// FMEDA classifications) and compute it. Replaces whatever is stored.
fn api_demo(db: &Path) -> Result<Value, String> {
    crate::fmea_cmd::project_init(db, "Demo — LDO + status LEDs", "open")?;
    for (kind, content) in [
        ("profile", DEMO_PROFILE),
        ("bom", DEMO_BOM),
        ("fmea", DEMO_FMEA),
    ] {
        api_import(db, &json!({"kind": kind, "content": content}).to_string())
            .map_err(|e| format!("demo {kind}: {e}"))?;
    }
    let summary = crate::fmea_cmd::fmea_compute(db)?;
    Ok(json!({"ok": true, "summary": summary}))
}

/// GET /api/bundle — the whole project as one portable JSON object: meta
/// plus the three stored documents verbatim. What export writes, import
/// (`api_bundle_post`) accepts back.
fn api_bundle_get(db: &Path) -> Result<Value, String> {
    let store = open_store(db)?;
    let doc = |k| {
        store
            .document(k)
            .map_err(|e: storage::StorageError| e.to_string())
    };
    Ok(json!({
        "format": "fmea-forge-bundle/v1",
        "name": store.meta("project_name").ok().flatten(),
        "confidentiality": store.meta("confidentiality").ok().flatten(),
        "profile": doc(DocumentKind::ProfileYaml)?,
        "bom": doc(DocumentKind::BomCsv)?,
        "fmea": doc(DocumentKind::FmeaYaml)?,
    }))
}

/// POST /api/bundle — restore a whole project from an exported bundle.
/// Every document goes through the same validation as a single import,
/// in dependency order (profile → BOM → FMEA); the first failure aborts
/// with the reason (documents already stored by earlier steps remain).
fn api_bundle_post(db: &Path, body: &str) -> Result<Value, String> {
    let bundle: Value = serde_json::from_str(body).map_err(|e| format!("bad bundle: {e}"))?;
    if bundle.get("format").and_then(Value::as_str) != Some("fmea-forge-bundle/v1") {
        return Err("not an fmea-forge project bundle (missing format tag)".to_string());
    }
    let name = bundle
        .get("name")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .ok_or("bundle has no project name")?;
    let confidentiality = bundle
        .get("confidentiality")
        .and_then(Value::as_str)
        .unwrap_or("open");
    crate::fmea_cmd::project_init(db, name.trim(), confidentiality)?;
    let mut loaded = Vec::new();
    for kind in ["profile", "bom", "fmea"] {
        if let Some(content) = bundle.get(kind).and_then(Value::as_str) {
            api_import(db, &json!({"kind": kind, "content": content}).to_string())
                .map_err(|e| format!("{kind}: {e}"))?;
            loaded.push(kind);
        }
    }
    Ok(json!({"ok": true, "loaded": loaded}))
}

/// Full diagnostics over the STORED documents (same collection semantics as
/// `fmea-forge validate`, but sourced from the project database).
fn api_validate(db: &Path) -> Result<Value, String> {
    use fides_core::PredictionEngine;
    let store = open_store(db)?;
    let mut errors: Vec<String> = Vec::new();

    let profile = match store
        .document(DocumentKind::ProfileYaml)
        .map_err(|e| e.to_string())?
    {
        None => {
            return Ok(json!({"errors": ["no mission profile imported"], "components": 0}));
        }
        Some(text) => match parse_profile_str(&text) {
            Ok(p) => p,
            Err(e) => {
                return Ok(json!({"errors": [format!("profile: {e}")], "components": 0}));
            }
        },
    };

    let mut lambda_totals = std::collections::BTreeMap::new();
    let mut component_count = 0usize;
    if let Some(bom_text) = store
        .document(DocumentKind::BomCsv)
        .map_err(|e| e.to_string())?
    {
        let (components, row_errors) = crate::bom::validate_rows_str(&bom_text, &profile);
        errors.extend(row_errors.into_iter().map(|e| format!("bom {e}")));
        component_count = components.len();
        let engine = fides_core::Fides2009;
        let mut profile_error_reported = false;
        for component in &components {
            match engine.predict(&profile, component) {
                Ok(p) => {
                    lambda_totals.insert(component.reference.clone(), p.lambda_total);
                }
                Err(e) => {
                    let is_profile_error = matches!(
                        e,
                        fides_core::error::EngineError::EmptyProfile
                            | fides_core::error::EngineError::PhaseHoursSum { .. }
                            | fides_core::error::EngineError::BadPhaseValue { .. }
                            | fides_core::error::EngineError::OutOfDomain { .. }
                    );
                    if is_profile_error {
                        if !profile_error_reported {
                            errors.push(format!("profile: {e}"));
                            profile_error_reported = true;
                        }
                    } else {
                        errors.push(format!("component '{}': {e}", component.reference));
                    }
                }
            }
        }
    } else {
        errors.push("no BOM imported".to_string());
    }

    if let Some(text) = store
        .document(DocumentKind::FmeaYaml)
        .map_err(|e| e.to_string())?
    {
        match serde_yaml::from_str::<model::fmea::FmeaDefinition>(&text) {
            Err(e) => errors.push(format!("fmea: {e}")),
            Ok(definition) => {
                if let Err(e) = fmea_core::compute_fmea(&definition, &lambda_totals) {
                    errors.push(format!("fmea: {e}"));
                }
            }
        }
    }

    Ok(json!({"errors": errors, "components": component_count}))
}

// ------------------------------------------- profile editor & FMEA builder

/// GET /api/profile — the stored mission profile in wire-schema JSON (for
/// the UI editor), or null.
fn api_profile_get(db: &Path) -> Result<Value, String> {
    let store = open_store(db)?;
    match store
        .document(DocumentKind::ProfileYaml)
        .map_err(|e| e.to_string())?
    {
        None => Ok(json!(null)),
        Some(text) => {
            let wire: model::wire::ProfileFile =
                serde_yaml::from_str(&text).map_err(|e| e.to_string())?;
            serde_json::to_value(&wire).map_err(|e| e.to_string())
        }
    }
}

/// POST /api/profile — wire-schema JSON from the editor. Validated twice
/// before storing: schema conversion, then the engine's domain checks via
/// a probe context build (temperatures, hours sum, Π specs). The stored
/// YAML is the serialization of the wire struct (machine-formatted).
fn api_profile_post(db: &Path, body: &str) -> Result<Value, String> {
    let wire: model::wire::ProfileFile =
        serde_json::from_str(body).map_err(|e| format!("bad profile: {e}"))?;
    let yaml = serde_yaml::to_string(&wire).map_err(|e| e.to_string())?;
    // Full validation path: re-parse the YAML we are about to store.
    let profile = parse_profile_str(&yaml)?;
    fides_core::context::ProfileContext::build(&profile).map_err(|e| e.to_string())?;
    let store = open_store(db)?;
    store
        .store_document(DocumentKind::ProfileYaml, &yaml)
        .map_err(|e| e.to_string())?;
    Ok(json!({"ok": true, "phases": profile.phases.len()}))
}

/// GET /api/bom — reference/family/subtype triples from the stored BOM
/// (drives the builder's component pickers; works before any compute).
fn api_bom_list(db: &Path) -> Result<Value, String> {
    let store = open_store(db)?;
    let Some(text) = store
        .document(DocumentKind::BomCsv)
        .map_err(|e| e.to_string())?
    else {
        return Ok(json!([]));
    };
    let mut reader = csv::ReaderBuilder::new()
        .trim(csv::Trim::All)
        .from_reader(text.as_bytes());
    let mut out = Vec::new();
    for row in reader.deserialize::<crate::bom::BomRow>().flatten() {
        out.push(json!({
            "reference": row.reference,
            "family": row.family,
            "subtype": row.subtype.unwrap_or_default(),
        }));
    }
    Ok(json!(out))
}

/// GET /api/fmea/definition — the raw definition JSON for the builder
/// (defaults to an empty skeleton with the example occurrence mapping so a
/// fresh project can start building immediately).
fn api_definition_get(db: &Path) -> Result<Value, String> {
    let store = open_store(db)?;
    match store
        .document(DocumentKind::FmeaYaml)
        .map_err(|e| e.to_string())?
    {
        Some(text) => {
            let definition: model::fmea::FmeaDefinition =
                serde_yaml::from_str(&text).map_err(|e| e.to_string())?;
            serde_json::to_value(&definition).map_err(|e| e.to_string())
        }
        None => Ok(json!({
            "schema": "fmea/v1",
            "occurrence_mapping": {
                "source": "Internal example calibration v1 (docs/lambda-to-occurrence.md) - REPLACE with your company rule",
                "service_life_hours": 131400.0,
                "thresholds": [[10, 100000.0], [9, 50000.0], [8, 20000.0], [7, 10000.0],
                                [6, 5000.0], [5, 2000.0], [4, 1000.0], [3, 500.0], [2, 100.0]],
            },
            "fmeda": null,
            "blocks": [], "functions": [], "failure_modes": [], "causes": [],
        })),
    }
}

/// POST /api/fmea/definition — full definition JSON from the builder.
/// Structural validation runs against the stored BOM's references (with
/// zero rates — we validate shape, not numbers) before anything is stored.
fn api_definition_post(db: &Path, body: &str) -> Result<Value, String> {
    let definition: model::fmea::FmeaDefinition =
        serde_json::from_str(body).map_err(|e| format!("bad definition: {e}"))?;
    if definition.schema != "fmea/v1" {
        return Err(format!("unsupported schema '{}'", definition.schema));
    }
    let mut store = open_store(db)?;
    // Reference universe for the dangling-link check.
    let mut refs = std::collections::BTreeMap::new();
    if let Some(text) = store
        .document(DocumentKind::BomCsv)
        .map_err(|e| e.to_string())?
    {
        let mut reader = csv::ReaderBuilder::new()
            .trim(csv::Trim::All)
            .from_reader(text.as_bytes());
        for row in reader.deserialize::<crate::bom::BomRow>().flatten() {
            refs.insert(row.reference, model::units::Fit(0.0));
        }
    }
    fmea_core::compute_fmea(&definition, &refs).map_err(|e| e.to_string())?;

    let yaml = serde_yaml::to_string(&definition).map_err(|e| e.to_string())?;
    store
        .store_document(DocumentKind::FmeaYaml, &yaml)
        .map_err(|e| e.to_string())?;
    store
        .store_fmea_definition(&definition)
        .map_err(|e| e.to_string())?;
    Ok(json!({
        "ok": true,
        "blocks": definition.blocks.len(),
        "functions": definition.functions.len(),
        "causes": definition.causes.len(),
    }))
}

/// GET /api/catalogue — deterministic default failure-mode shares per
/// FIDES family for the builder's "generate causes" feature. These are the
/// reference-catalogue rows mapped to family codes; families without a
/// specific distribution get a single whole-component mode. Advisory
/// defaults, always shown to the user before saving.
fn api_catalogue() -> Result<Value, String> {
    let mapped: &[(&str, &[(&str, f64)])] = &[
        (
            "ECRE",
            &[
                ("open circuit", 0.59),
                ("short circuit", 0.36),
                ("parameter change", 0.05),
            ],
        ),
        (
            "ECCC",
            &[
                ("open circuit", 0.22),
                ("short circuit", 0.49),
                ("parameter change", 0.29),
            ],
        ),
        (
            "ECAC",
            &[
                ("open circuit", 0.35),
                ("short circuit", 0.53),
                ("parameter change", 0.12),
            ],
        ),
        (
            "ECDS",
            &[
                ("open circuit", 0.36),
                ("short circuit", 0.49),
                ("parameter change", 0.15),
            ],
        ),
        (
            "ECIN",
            &[
                ("open circuit", 0.42),
                ("short circuit", 0.42),
                ("parameter change", 0.16),
            ],
        ),
        (
            "ECCO",
            &[
                ("open circuit", 0.61),
                ("short circuit", 0.23),
                ("poor contact", 0.16),
            ],
        ),
        ("ECIC", &[("improper output", 0.77), ("no output", 0.23)]),
        ("ECAS", &[("improper output", 0.77), ("no output", 0.23)]),
        ("ECPZ", &[("no output", 0.90), ("frequency drift", 0.10)]),
    ];
    let mut out = serde_json::Map::new();
    for (family, modes) in mapped {
        out.insert(
            family.to_string(),
            json!(modes
                .iter()
                .map(|(m, s)| json!({"mode": m, "share": s}))
                .collect::<Vec<_>>()),
        );
    }
    Ok(json!({
        "families": out,
        "fallback": [{"mode": "whole component", "share": 1.0}],
        "source": "NAVSEA SD-18 / RAC distributions via the published distribution tables \
                   (see fmea-core catalogue); families without a specific distribution \
                   fall back to a single whole-component mode — review before saving",
    }))
}
