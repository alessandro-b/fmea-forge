//! Phase-3 AI commands. Every function takes `&dyn Provider` so tests run
//! against `MockProvider` — no network in the test suite. The binary wires
//! in `AnthropicProvider::from_env()`.
//!
//! Confidentiality is read from the project database and enforced by the
//! harness [`harness::redaction::Redactor`]; a `sealed` project refuses
//! every AI command before any data is assembled.

use std::path::Path;

use harness::advisor::{self, ProjectSnapshot, RawBomLine};
use harness::contracts::FailureModeSuggestions;
use harness::redaction::{parse_confidentiality, Redactor};
use harness::Provider;
use model::fmea::FmeaDefinition;
use storage::{DocumentKind, Store};

/// (reference, family, subtype) triple per BOM component.
pub type ComponentSummary = (String, String, String);

/// Minimal read of the stored BOM: (reference, family, subtype) triples.
fn bom_summary(bom_csv: &str) -> Result<Vec<ComponentSummary>, String> {
    let mut reader = csv::ReaderBuilder::new()
        .trim(csv::Trim::All)
        .from_reader(bom_csv.as_bytes());
    let mut out = Vec::new();
    for row in reader.deserialize::<crate::bom::BomRow>() {
        let row = row.map_err(|e| format!("stored BOM: {e}"))?;
        out.push((row.reference, row.family, row.subtype.unwrap_or_default()));
    }
    Ok(out)
}

fn open_project(db: &Path) -> Result<(Store, Redactor), String> {
    let store = Store::open(db).map_err(|e| e.to_string())?;
    let confidentiality = parse_confidentiality(
        &store
            .meta("confidentiality")
            .map_err(|e| e.to_string())?
            .unwrap_or_default(),
    );
    let redactor = Redactor::new(confidentiality).map_err(|e| e.to_string())?;
    Ok((store, redactor))
}

fn load_fmea(store: &Store) -> Result<Option<FmeaDefinition>, String> {
    match store
        .document(DocumentKind::FmeaYaml)
        .map_err(|e| e.to_string())?
    {
        Some(text) => Ok(Some(
            serde_yaml::from_str(&text).map_err(|e| format!("fmea: {e}"))?,
        )),
        None => Ok(None),
    }
}

/// `ai classify`: raw BOM CSV (`reference,description`) → suggestions YAML.
/// Standalone (no DB needed) — takes the confidentiality level as an
/// argument since the project may not exist yet.
pub fn classify(
    provider: &dyn Provider,
    raw_bom: &Path,
    confidentiality: &str,
    out: &Path,
) -> Result<String, String> {
    let mut redactor =
        Redactor::new(parse_confidentiality(confidentiality)).map_err(|e| e.to_string())?;
    let mut reader = csv::ReaderBuilder::new()
        .trim(csv::Trim::All)
        .from_path(raw_bom)
        .map_err(|e| format!("read {}: {e}", raw_bom.display()))?;
    let headers = reader.headers().map_err(|e| e.to_string())?.clone();
    let ref_idx = headers
        .iter()
        .position(|h| h == "reference")
        .ok_or("missing 'reference' column")?;
    let desc_idx = headers
        .iter()
        .position(|h| h == "description")
        .ok_or("missing 'description' column")?;
    let mut lines = Vec::new();
    for record in reader.records() {
        let record = record.map_err(|e| e.to_string())?;
        lines.push(RawBomLine {
            reference: record.get(ref_idx).unwrap_or_default().to_string(),
            description: record.get(desc_idx).unwrap_or_default().to_string(),
        });
    }
    let result =
        advisor::classify_bom(provider, &mut redactor, &lines).map_err(|e| e.to_string())?;
    let yaml = serde_yaml::to_string(&result).map_err(|e| e.to_string())?;
    std::fs::write(out, &yaml).map_err(|e| format!("write {}: {e}", out.display()))?;
    Ok(format!(
        "{} classification suggestions written to {} (provider {}) — review before use\n",
        result.items.len(),
        out.display(),
        provider.label()
    ))
}

fn snapshot_from_store(
    store: &Store,
) -> Result<(Vec<ComponentSummary>, Option<FmeaDefinition>), String> {
    let bom_text = store
        .document(DocumentKind::BomCsv)
        .map_err(|e| e.to_string())?
        .ok_or("missing BOM — run `project import --bom` first")?;
    Ok((bom_summary(&bom_text)?, load_fmea(store)?))
}

/// `ai suggest-modes`: project DB → failure-mode/cause suggestions YAML.
pub fn suggest_modes(provider: &dyn Provider, db: &Path, out: &Path) -> Result<String, String> {
    let (store, mut redactor) = open_project(db)?;
    let (components, fmea) = snapshot_from_store(&store)?;
    let snapshot = ProjectSnapshot {
        components,
        fmea: fmea.as_ref(),
    };
    let result =
        advisor::suggest_modes(provider, &mut redactor, &snapshot).map_err(|e| e.to_string())?;
    let yaml = serde_yaml::to_string(&result).map_err(|e| e.to_string())?;
    std::fs::write(out, &yaml).map_err(|e| format!("write {}: {e}", out.display()))?;
    Ok(format!(
        "{} suggestions written to {} (provider {}) — accept explicitly with \
         `fmea-forge ai accept --db ... --suggestions {} --ids <id,...>`\n",
        result.suggestions.len(),
        out.display(),
        provider.label(),
        out.display()
    ))
}

/// Deterministic bookkeeping gaps, computed in plain code (never by AI).
pub fn deterministic_gaps(
    components: &[ComponentSummary],
    fmea: Option<&FmeaDefinition>,
) -> Vec<String> {
    let mut gaps = Vec::new();
    let Some(fmea) = fmea else {
        gaps.push("no FMEA tree defined at all".to_string());
        return gaps;
    };
    for (reference, _, _) in components {
        let linked = fmea
            .causes
            .iter()
            .any(|c| c.components.iter().any(|l| &l.reference == reference));
        if !linked {
            gaps.push(format!("component {reference} is not linked to any cause"));
        }
    }
    for f in &fmea.functions {
        if !fmea.failure_modes.iter().any(|m| m.function_id == f.id) {
            gaps.push(format!("function {} has no failure modes", f.id));
        }
    }
    for m in &fmea.failure_modes {
        if !fmea.causes.iter().any(|c| c.mode_id == m.id) {
            gaps.push(format!("failure mode {} has no causes", m.id));
        }
    }
    gaps
}

/// `ai critique`: project DB → coverage findings (printed, not persisted).
pub fn critique(provider: &dyn Provider, db: &Path) -> Result<String, String> {
    let (store, mut redactor) = open_project(db)?;
    let (components, fmea) = snapshot_from_store(&store)?;
    let gaps = deterministic_gaps(&components, fmea.as_ref());
    let snapshot = ProjectSnapshot {
        components,
        fmea: fmea.as_ref(),
    };
    let result =
        advisor::critique(provider, &mut redactor, &snapshot, &gaps).map_err(|e| e.to_string())?;
    let mut out = format!(
        "Coverage critique ({} findings, provider {}) — advisory only:\n\n",
        result.findings.len(),
        provider.label()
    );
    for f in &result.findings {
        out.push_str(&format!(
            "[{}] {}\n    {}\n    → {}\n",
            f.severity.to_uppercase(),
            f.subject,
            f.description,
            f.recommendation
        ));
    }
    Ok(out)
}

/// `ai accept`: the explicit human-approval step. Merges the chosen
/// suggestion ids into the stored FMEA definition (provenance
/// `ai_suggested_accepted`) and re-stores it. Results must be recomputed.
pub fn accept(db: &Path, suggestions_path: &Path, ids: &[String]) -> Result<String, String> {
    let mut store = Store::open(db).map_err(|e| e.to_string())?;
    let mut fmea = load_fmea(&store)?
        .ok_or("missing FMEA definition — import one before accepting suggestions")?;
    let text = std::fs::read_to_string(suggestions_path)
        .map_err(|e| format!("read {}: {e}", suggestions_path.display()))?;
    let suggestions: FailureModeSuggestions =
        serde_yaml::from_str(&text).map_err(|e| format!("suggestions: {e}"))?;

    let merged =
        advisor::accept_suggestions(&mut fmea, &suggestions, ids).map_err(|e| e.to_string())?;

    // Persist the updated definition: both the raw document (source of
    // truth for recompute) and the structured tables.
    let yaml = serde_yaml::to_string(&fmea).map_err(|e| e.to_string())?;
    store
        .store_document(DocumentKind::FmeaYaml, &yaml)
        .map_err(|e| e.to_string())?;
    store
        .store_fmea_definition(&fmea)
        .map_err(|e| e.to_string())?;

    Ok(format!(
        "accepted {} suggestion(s) → causes {} (provenance: AI suggested, accepted). \
         Run `fmea-forge fmea compute` to refresh results.\n",
        merged.len(),
        merged.join(", ")
    ))
}
