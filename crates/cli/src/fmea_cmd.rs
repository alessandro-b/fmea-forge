//! Phase-2 command pipelines: project init/import, FMEA compute, Excel
//! export. The SQLite project database is the source of truth; raw input
//! documents are stored verbatim on import and recomputed from there.

use std::path::Path;

use fides_core::{Fides2009, PredictionEngine};
use model::fmea::FmeaDefinition;
use model::project::Confidentiality;
use model::wire::ProfileFile;
use storage::{DocumentKind, Store};

use crate::bom;

fn parse_profile(text: &str) -> Result<model::profile::MissionProfile, String> {
    let file: ProfileFile = serde_yaml::from_str(text).map_err(|e| format!("profile: {e}"))?;
    file.into_mission_profile()
}

pub fn project_init(db: &Path, name: &str, confidentiality: &str) -> Result<(), String> {
    let c = match confidentiality.to_ascii_lowercase().as_str() {
        "open" => Confidentiality::Open,
        "restricted" => Confidentiality::Restricted,
        "sealed" => Confidentiality::Sealed,
        other => {
            return Err(format!(
                "unknown confidentiality '{other}' (open|restricted|sealed)"
            ))
        }
    };
    let store = Store::open(db).map_err(|e| e.to_string())?;
    store.set_project(name, c).map_err(|e| e.to_string())?;
    Ok(())
}

/// Import any subset of the three input documents; each is validated by
/// parsing before it is stored.
pub fn project_import(
    db: &Path,
    bom_path: Option<&Path>,
    profile_path: Option<&Path>,
    fmea_path: Option<&Path>,
) -> Result<(), String> {
    let store = Store::open(db).map_err(|e| e.to_string())?;

    if let Some(p) = profile_path {
        let text = std::fs::read_to_string(p).map_err(|e| format!("read {}: {e}", p.display()))?;
        parse_profile(&text)?; // validate before storing
        store
            .store_document(DocumentKind::ProfileYaml, &text)
            .map_err(|e| e.to_string())?;
    }
    if let Some(p) = bom_path {
        let text = std::fs::read_to_string(p).map_err(|e| format!("read {}: {e}", p.display()))?;
        // Validation needs the profile (per-phase columns): parse it if present.
        if let Some(profile_text) = store
            .document(DocumentKind::ProfileYaml)
            .map_err(|e| e.to_string())?
        {
            let profile = parse_profile(&profile_text)?;
            bom::read_bom(p, &profile)?;
            let _ = profile;
        }
        store
            .store_document(DocumentKind::BomCsv, &text)
            .map_err(|e| e.to_string())?;
    }
    if let Some(p) = fmea_path {
        let text = std::fs::read_to_string(p).map_err(|e| format!("read {}: {e}", p.display()))?;
        let definition: FmeaDefinition =
            serde_yaml::from_str(&text).map_err(|e| format!("fmea: {e}"))?;
        if definition.schema != "fmea/v1" {
            return Err(format!("fmea: unsupported schema '{}'", definition.schema));
        }
        store
            .store_document(DocumentKind::FmeaYaml, &text)
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Compute λ for the stored BOM and derive the FMEA quantities; everything
/// is persisted and a summary is returned for display.
pub fn fmea_compute(db: &Path) -> Result<String, String> {
    let mut store = Store::open(db).map_err(|e| e.to_string())?;

    let profile_text = store
        .document(DocumentKind::ProfileYaml)
        .map_err(|e| e.to_string())?
        .ok_or("missing mission profile — run `project import --profile` first")?;
    let bom_text = store
        .document(DocumentKind::BomCsv)
        .map_err(|e| e.to_string())?
        .ok_or("missing BOM — run `project import --bom` first")?;
    let profile = parse_profile(&profile_text)?;

    // The stored document is exactly what gets computed, parsed in memory —
    // a fixed temp-file path here raced between concurrent UI servers.
    let (components, errors) = bom::validate_rows_str(&bom_text, &profile);
    if !errors.is_empty() {
        return Err(format!("BOM: {}", errors.join("; ")));
    }
    if components.is_empty() {
        return Err("BOM contains no components".to_string());
    }

    let system = Fides2009
        .predict_system(&profile, &components)
        .map_err(|e| format!("engine error: {e}"))?;
    store
        .store_lambda_results(&system)
        .map_err(|e| e.to_string())?;

    let mut summary = format!(
        "λ computed for {} components; λ system = {:.6} FIT\n",
        system.components.len(),
        system.lambda_system.value()
    );

    if let Some(fmea_text) = store
        .document(DocumentKind::FmeaYaml)
        .map_err(|e| e.to_string())?
    {
        let definition: FmeaDefinition =
            serde_yaml::from_str(&fmea_text).map_err(|e| format!("fmea: {e}"))?;
        let totals = store.lambda_totals().map_err(|e| e.to_string())?;
        let results =
            fmea_core::compute_fmea(&definition, &totals).map_err(|e| format!("fmea: {e}"))?;
        store
            .store_fmea_definition(&definition)
            .map_err(|e| e.to_string())?;
        store
            .store_fmea_results(&results)
            .map_err(|e| e.to_string())?;

        let worst = results.causes.iter().max_by_key(|c| c.rpn);
        summary.push_str(&format!(
            "FMEA: {} blocks, {} functions, {} failure modes, {} causes\n",
            definition.blocks.len(),
            definition.functions.len(),
            definition.failure_modes.len(),
            definition.causes.len()
        ));
        if let Some(w) = worst {
            summary.push_str(&format!(
                "highest RPN {} on cause '{}' (λ {:.4} FIT → O {})\n",
                w.rpn,
                w.cause_id,
                w.lambda.value(),
                w.occurrence
            ));
        }

        // FMEDA (Phase 4, docs/fmeda-spec.md): runs when any cause carries a
        // safety classification.
        if definition.causes.iter().any(|c| c.fmeda.is_some()) {
            let lambda_by_cause: std::collections::BTreeMap<&str, f64> = results
                .causes
                .iter()
                .map(|c| (c.cause_id.as_str(), c.lambda.value()))
                .collect();
            let mut entries = Vec::new();
            let mut scope: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
            for cause in &definition.causes {
                let Some(fmeda) = &cause.fmeda else { continue };
                for link in &cause.components {
                    scope.insert(link.reference.as_str());
                }
                entries.push(fmea_core::FmedaEntry {
                    label: cause.id.clone(),
                    lambda: model::units::Fit(
                        lambda_by_cause
                            .get(cause.id.as_str())
                            .copied()
                            .unwrap_or(0.0),
                    ),
                    class: fmeda.classification,
                    coverage: fmeda.coverage,
                });
            }
            // Item rate = Σ λ_total of the components in FMEDA scope.
            let lambda_item: f64 = scope
                .iter()
                .map(|reference| totals.get(*reference).map(|f| f.value()).unwrap_or(0.0))
                .sum();
            let config = definition
                .fmeda
                .clone()
                .unwrap_or(model::fmea::FmedaConfig {
                    asil: None,
                    lifetime_hours: None,
                    dual_points: Vec::new(),
                });
            let fmeda = fmea_core::compute_fmeda(
                &entries,
                model::units::Fit(lambda_item),
                config.asil,
                config.lifetime_hours,
                &config.dual_points,
            )
            .map_err(|e| format!("fmeda: {e}"))?;
            store
                .store_fmeda_result(&fmeda)
                .map_err(|e| e.to_string())?;

            summary.push_str(&format!(
                "FMEDA: λ_item {:.4} FIT ({} entries, unclassified {:.4} FIT)\n\
                 SPFM {:.2}% | LFM {:.2}% (ISO C.6; simplified {:.2}%) | PMHF {:.3e} /h{}\n",
                fmeda.lambda_item.value(),
                entries.len(),
                fmeda.unclassified.value(),
                fmeda.spfm * 100.0,
                fmeda.lfm_iso * 100.0,
                fmeda.lfm_simplified * 100.0,
                fmeda.pmhf_per_hour,
                if fmeda.dual_point_pairs == 0 {
                    " (first-order)"
                } else {
                    ""
                },
            ));
            if let Some(t) = &fmeda.targets {
                summary.push_str(&format!(
                    "ASIL {:?} targets: SPFM ≥{:.0}% {} | LFM ≥{:.0}% {} | PMHF <{:.0e}/h {}\n",
                    t.asil,
                    t.spfm_target * 100.0,
                    if t.spfm_pass { "PASS" } else { "FAIL" },
                    t.lfm_target * 100.0,
                    if t.lfm_pass { "PASS" } else { "FAIL" },
                    t.pmhf_target_per_hour,
                    if t.pmhf_pass { "PASS" } else { "FAIL" },
                ));
            }
        }
    } else {
        summary.push_str("no FMEA definition imported — λ results stored, tree skipped\n");
    }
    Ok(summary)
}

/// List the failure-mode distribution reference catalogue.
pub fn catalogue_listing(query: &str) -> String {
    let rows = if query.is_empty() {
        fmea_core::catalogue::MODE_DISTRIBUTIONS
            .iter()
            .collect::<Vec<_>>()
    } else {
        fmea_core::catalogue::lookup(query)
    };
    let mut out = String::from(
        "Failure-mode distribution reference (NAVSEA SD-18 / RAC via published distribution tables;\n\
         advisory defaults — override per cause in the FMEA definition):\n\n",
    );
    for d in rows {
        out.push_str(&format!("  {}\n", d.applies_to));
        for (mode, share) in d.modes {
            out.push_str(&format!("      {mode:<18} {share:.2}\n"));
        }
    }
    out
}
