//! Excel export (Phase 2, brief §3): a classic DFMEA worksheet, the λ
//! report and an Info sheet that documents the λ→Occurrence mapping used —
//! the derivation must be auditable from the exported file alone.

use std::path::Path;

use rust_xlsxwriter::{Format, Workbook};
use storage::{DocumentKind, Store};

use model::fmea::{FmeaDefinition, Provenance};

pub fn export_xlsx(db: &Path, out: &Path) -> Result<(), String> {
    let store = Store::open(db).map_err(|e| e.to_string())?;
    let definition_text = store
        .document(DocumentKind::FmeaYaml)
        .map_err(|e| e.to_string())?
        .ok_or("missing FMEA definition — import and compute first")?;
    let definition: FmeaDefinition =
        serde_yaml::from_str(&definition_text).map_err(|e| format!("fmea: {e}"))?;
    let cause_results = store.cause_results().map_err(|e| e.to_string())?;
    let mode_results = store.mode_results().map_err(|e| e.to_string())?;
    if cause_results.is_empty() {
        return Err("no computed results — run `fmea compute` first".into());
    }
    let lambda_rows = store.lambda_rows().map_err(|e| e.to_string())?;

    let mut workbook = Workbook::new();
    let header = Format::new().set_bold();
    let err = |e: rust_xlsxwriter::XlsxError| e.to_string();

    // ------------------------------------------------------------- FMEA sheet
    {
        let sheet = workbook.add_worksheet().set_name("FMEA").map_err(err)?;
        let columns = [
            "Block",
            "Function",
            "Failure mode",
            "Effect",
            "S",
            "Cause",
            "Components (share)",
            "λ cause [FIT]",
            "P over life [ppm]",
            "O (derived)",
            "Prevention control",
            "Detection control",
            "D",
            "RPN",
            "Provenance",
            "FMEDA class",
            "FMEDA coverage",
            "FMEDA mechanism",
        ];
        for (c, name) in columns.iter().enumerate() {
            sheet
                .write_with_format(0, c as u16, *name, &header)
                .map_err(err)?;
        }
        for (i, cause) in definition.causes.iter().enumerate() {
            let row = (i + 1) as u32;
            let mode = definition
                .failure_modes
                .iter()
                .find(|m| m.id == cause.mode_id);
            let function =
                mode.and_then(|m| definition.functions.iter().find(|f| f.id == m.function_id));
            let block =
                function.and_then(|f| definition.blocks.iter().find(|b| b.id == f.block_id));
            let (lambda, ppm, occurrence, rpn) = cause_results
                .get(&cause.id)
                .copied()
                .unwrap_or((0.0, 0.0, 1, 0));
            let components = cause
                .components
                .iter()
                .map(|l| format!("{} ({:.2})", l.reference, l.share))
                .collect::<Vec<_>>()
                .join(", ");
            let provenance = match cause.provenance {
                Provenance::Human => "Human",
                Provenance::AiSuggestedAccepted => "AI suggested, accepted",
                Provenance::DerivedFromLambda => "Derived from λ",
            };
            sheet
                .write(row, 0, block.map(|b| b.name.as_str()).unwrap_or("?"))
                .map_err(err)?;
            sheet
                .write(row, 1, function.map(|f| f.name.as_str()).unwrap_or("?"))
                .map_err(err)?;
            sheet
                .write(row, 2, mode.map(|m| m.name.as_str()).unwrap_or("?"))
                .map_err(err)?;
            sheet
                .write(row, 3, mode.map(|m| m.effect.as_str()).unwrap_or(""))
                .map_err(err)?;
            sheet
                .write(row, 4, mode.map(|m| f64::from(m.severity.0)).unwrap_or(0.0))
                .map_err(err)?;
            sheet.write(row, 5, cause.name.as_str()).map_err(err)?;
            sheet.write(row, 6, components).map_err(err)?;
            sheet.write(row, 7, lambda).map_err(err)?;
            sheet.write(row, 8, ppm).map_err(err)?;
            sheet.write(row, 9, f64::from(occurrence)).map_err(err)?;
            sheet
                .write(row, 10, cause.prevention_control.as_str())
                .map_err(err)?;
            sheet
                .write(row, 11, cause.detection_control.as_str())
                .map_err(err)?;
            sheet
                .write(row, 12, f64::from(cause.detection.0))
                .map_err(err)?;
            sheet.write(row, 13, f64::from(rpn)).map_err(err)?;
            sheet.write(row, 14, provenance).map_err(err)?;
            if let Some(fmeda) = &cause.fmeda {
                let class = match fmeda.classification {
                    model::fmea::FmedaClass::SafeUndetected => "SU",
                    model::fmea::FmedaClass::SafeDetected => "SD",
                    model::fmea::FmedaClass::DangerousDetected => "DD",
                    model::fmea::FmedaClass::DangerousUndetected => "DU",
                };
                sheet.write(row, 15, class).map_err(err)?;
                if let Some(coverage) = fmeda.coverage {
                    sheet.write(row, 16, coverage).map_err(err)?;
                }
                sheet
                    .write(row, 17, fmeda.mechanism.as_str())
                    .map_err(err)?;
            }
        }
    }

    // ------------------------------------------------------------ Modes sheet
    {
        let sheet = workbook.add_worksheet().set_name("Modes").map_err(err)?;
        for (c, name) in ["Failure mode", "λ mode [FIT]", "O (derived)", "Max RPN"]
            .iter()
            .enumerate()
        {
            sheet
                .write_with_format(0, c as u16, *name, &header)
                .map_err(err)?;
        }
        for (i, mode) in definition.failure_modes.iter().enumerate() {
            let (lambda, occurrence, max_rpn) =
                mode_results.get(&mode.id).copied().unwrap_or((0.0, 1, 0));
            let row = (i + 1) as u32;
            sheet.write(row, 0, mode.name.as_str()).map_err(err)?;
            sheet.write(row, 1, lambda).map_err(err)?;
            sheet.write(row, 2, f64::from(occurrence)).map_err(err)?;
            sheet.write(row, 3, f64::from(max_rpn)).map_err(err)?;
        }
    }

    // ----------------------------------------------------------- Lambda sheet
    {
        let sheet = workbook.add_worksheet().set_name("Lambda").map_err(err)?;
        let columns = [
            "Reference",
            "Qty",
            "λ unit [FIT]",
            "λ total [FIT]",
            "Thermal",
            "Thermal cycling",
            "Mechanical",
            "Humidity",
            "Thermo-electrical",
            "Chemical",
            "Electrical",
            "Limited life",
        ];
        for (c, name) in columns.iter().enumerate() {
            sheet
                .write_with_format(0, c as u16, *name, &header)
                .map_err(err)?;
        }
        for (i, r) in lambda_rows.iter().enumerate() {
            let row = (i + 1) as u32;
            sheet.write(row, 0, r.reference.as_str()).map_err(err)?;
            sheet.write(row, 1, f64::from(r.quantity)).map_err(err)?;
            sheet.write(row, 2, r.lambda_unit).map_err(err)?;
            sheet.write(row, 3, r.lambda_total).map_err(err)?;
            sheet.write(row, 4, r.thermal).map_err(err)?;
            sheet.write(row, 5, r.thermal_cycling).map_err(err)?;
            sheet.write(row, 6, r.mechanical).map_err(err)?;
            sheet.write(row, 7, r.humidity).map_err(err)?;
            sheet.write(row, 8, r.thermo_electrical).map_err(err)?;
            sheet.write(row, 9, r.chemical).map_err(err)?;
            sheet.write(row, 10, r.electrical).map_err(err)?;
            sheet
                .write(row, 11, if r.limited_life { "yes" } else { "" })
                .map_err(err)?;
        }
    }

    // ------------------------------------------------------------- Info sheet
    {
        let sheet = workbook.add_worksheet().set_name("Info").map_err(err)?;
        let meta = |key: &str| store.meta(key).ok().flatten().unwrap_or_default();
        let mapping = &definition.occurrence_mapping;
        let mut row: u32 = 0;
        let mut kv = |sheet: &mut rust_xlsxwriter::Worksheet, k: &str, v: String| {
            let _ = sheet.write_with_format(row, 0, k, &header);
            let _ = sheet.write(row, 1, v);
            row += 1;
        };
        kv(sheet, "Project", meta("project_name"));
        kv(sheet, "Confidentiality", meta("confidentiality"));
        kv(
            sheet,
            "Engine",
            format!("{} {}", fides_core::ENGINE_NAME, fides_core::ENGINE_VERSION),
        );
        kv(sheet, "Methodology", fides_core::GUIDE_EDITION.to_string());
        kv(
            sheet,
            "Validation status",
            "Validated (33 golden cases, private validation suite)".into(),
        );
        kv(sheet, "λ system [FIT]", meta("lambda_system_fit"));
        kv(sheet, "", String::new());
        kv(sheet, "λ→Occurrence mapping", mapping.source.clone());
        kv(
            sheet,
            "Service life [h]",
            mapping.service_life_hours.to_string(),
        );
        kv(
            sheet,
            "Formula",
            "ppm = (1 - exp(-λ·1e-9·T_service)) · 1e6; O = highest class with ppm ≥ threshold; \
             see docs/lambda-to-occurrence.md"
                .into(),
        );
        for &(class, ppm) in &mapping.thresholds {
            kv(sheet, &format!("O = {class}"), format!("ppm ≥ {ppm}"));
        }
        kv(sheet, "O = 1", "below every threshold".into());

        // FMEDA metrics (Phase 4), when computed (docs/fmeda-spec.md).
        if let Ok(Some((values, targets))) = store.fmeda_result() {
            kv(sheet, "", String::new());
            kv(sheet, "FMEDA (ISO 26262)", "docs/fmeda-spec.md".into());
            for key in [
                "lambda_item",
                "du",
                "dd",
                "su_latent",
                "rhf",
                "unclassified",
                "spfm",
                "lfm_iso",
                "lfm_simplified",
                "pmhf_per_hour",
            ] {
                if let Some(v) = values.get(key) {
                    kv(sheet, key, v.to_string());
                }
            }
            if let Some((asil, spfm_pass, lfm_pass, pmhf_pass)) = targets {
                kv(
                    sheet,
                    "ASIL targets",
                    format!(
                        "ASIL {asil}: SPFM {} | LFM {} | PMHF {}",
                        if spfm_pass { "PASS" } else { "FAIL" },
                        if lfm_pass { "PASS" } else { "FAIL" },
                        if pmhf_pass { "PASS" } else { "FAIL" },
                    ),
                );
            }
        }
    }

    workbook.save(out).map_err(err)?;
    Ok(())
}
