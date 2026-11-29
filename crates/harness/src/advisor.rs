//! The three advisory tasks (brief §3 Phase 3): BOM classification,
//! failure-mode suggestion, coverage critique — plus the human-approval
//! merge that turns accepted suggestions into FMEA content with
//! `Provenance::AiSuggestedAccepted`.
//!
//! All project data enters through [`crate::redaction::Redactor`]; all
//! model output leaves through serde validation against the contracts.

use serde::de::DeserializeOwned;

use model::fmea::{Cause, ComponentShare, FailureMode, FmeaDefinition, Provenance, Rating};

use crate::contracts::*;
use crate::error::HarnessError;
use crate::provider::{CompletionRequest, Provider};
use crate::redaction::Redactor;

const SYSTEM: &str = "You are a reliability-engineering assistant embedded in an FMEA tool for \
electronic hardware (FIDES 2009 methodology). You produce SUGGESTIONS that a human reliability \
engineer will review; be precise, cite standard failure-mode knowledge (NAVSEA SD-18 / \
MIL-HDBK-338 style distributions), and when unsure say so via the confidence/severity fields \
rather than guessing confidently. Use only the FIDES catalogue codes provided in the task input; \
do not invent codes.";

/// Parse the provider's JSON against a contract, retrying once with the
/// parse error appended (the model sees why it failed).
fn validated<T: DeserializeOwned>(
    provider: &dyn Provider,
    request: CompletionRequest,
    contract: &'static str,
) -> Result<T, HarnessError> {
    let first = provider.complete(&request)?;
    match serde_json::from_str::<T>(&first) {
        Ok(v) => Ok(v),
        Err(e) => {
            let retry = CompletionRequest {
                system: request.system.clone(),
                user: format!(
                    "{}\n\nYour previous response failed validation ({e}). Respond again with \
                     JSON that satisfies the schema exactly.",
                    request.user
                ),
                schema: request.schema.clone(),
            };
            let second = provider.complete(&retry)?;
            serde_json::from_str::<T>(&second).map_err(|e| HarnessError::ContractViolation {
                contract,
                detail: e.to_string(),
            })
        }
    }
}

// ------------------------------------------------------- BOM classification

/// One raw BOM line as the user has it before classification.
pub struct RawBomLine {
    pub reference: String,
    pub description: String,
}

/// Suggest FIDES family/subtype codes for raw BOM lines. Under `Restricted`
/// confidentiality classification is refused in practice: descriptions are
/// the classification signal and they are redacted away, so we error early
/// with a clear message instead of sending empty prompts.
pub fn classify_bom(
    provider: &dyn Provider,
    redactor: &mut Redactor,
    lines: &[RawBomLine],
) -> Result<BomClassificationSuggestions, HarnessError> {
    if redactor.is_restricted() {
        return Err(HarnessError::Http(
            "BOM classification needs part descriptions, which 'restricted' confidentiality \
             does not allow off the machine; classify manually or set the project to 'open'"
                .into(),
        ));
    }
    let mut listing = String::new();
    for l in lines {
        let reference = redactor.reference(&l.reference, "PART");
        let description = redactor.free_text(&l.description);
        listing.push_str(&format!("{reference}: {description}\n"));
    }
    let user = format!(
        "Classify each BOM line into FIDES 2009 Electronic-Component catalogue codes.\n\
         Families: ECIC (integrated circuits), ECAS (ASIC), ECDS (discrete semiconductors), \
         ECLE (LED), ECOP (optocouplers), ECRE (resistors), ECFU (fuses), ECCC (ceramic \
         capacitors), ECAC (aluminium capacitors), ECTC (tantalum capacitors), ECIN \
         (magnetics), ECPZ (piezoelectric), ECRL (relays), ECSW (switches), ECPC (PCB), \
         ECCO (connectors). Suggest subtype/appendix codes only when confident in the exact \
         code; otherwise leave them empty and lower the confidence. Use family \"UNKNOWN\" \
         when a line is not an electronic component.\n\nBOM:\n{listing}"
    );
    let result: BomClassificationSuggestions = validated(
        provider,
        CompletionRequest {
            system: SYSTEM.into(),
            user,
            schema: bom_classification_schema(),
        },
        "bom-classification",
    )?;
    Ok(BomClassificationSuggestions {
        items: result
            .items
            .into_iter()
            .map(|mut item| {
                item.reference = redactor.resolve(&item.reference);
                item
            })
            .collect(),
    })
}

// ------------------------------------------- project snapshot for FMEA tasks

/// The slice of project state the FMEA advisory tasks see (already computed
/// by the caller from the project DB).
pub struct ProjectSnapshot<'a> {
    /// (reference, family code, subtype code) per BOM component.
    pub components: Vec<(String, String, String)>,
    pub fmea: Option<&'a FmeaDefinition>,
}

/// Render the snapshot through the redactor. Returns the text plus the
/// redactor now holding the pseudonym map for translating answers back.
fn render_snapshot(redactor: &mut Redactor, snapshot: &ProjectSnapshot) -> String {
    let mut out = String::from("Components (reference: family subtype):\n");
    for (reference, family, subtype) in &snapshot.components {
        let r = redactor.reference(reference, family);
        out.push_str(&format!("{r}: {family} {subtype}\n"));
    }
    if let Some(fmea) = snapshot.fmea {
        out.push_str("\nExisting FMEA tree:\n");
        for b in &fmea.blocks {
            out.push_str(&format!(
                "block {}: {}\n",
                b.id,
                redactor.free_text(&b.name)
            ));
        }
        for f in &fmea.functions {
            out.push_str(&format!(
                "function {} (block {}): {}\n",
                f.id,
                f.block_id,
                redactor.free_text(&f.name)
            ));
        }
        for m in &fmea.failure_modes {
            out.push_str(&format!(
                "mode {} (function {}): {} | effect: {} | S={}\n",
                m.id,
                m.function_id,
                redactor.free_text(&m.name),
                redactor.free_text(&m.effect),
                m.severity.0
            ));
        }
        for c in &fmea.causes {
            let links: Vec<String> = c
                .components
                .iter()
                .map(|l| {
                    let fam = snapshot
                        .components
                        .iter()
                        .find(|(r, _, _)| r == &l.reference)
                        .map(|(_, f, _)| f.as_str())
                        .unwrap_or("PART");
                    format!("{} ({})", redactor.reference(&l.reference, fam), l.share)
                })
                .collect();
            out.push_str(&format!(
                "cause {} (mode {}): {} | components: {} | D={}\n",
                c.id,
                c.mode_id,
                redactor.free_text(&c.name),
                links.join(", "),
                c.detection.0
            ));
        }
    } else {
        out.push_str("\nNo FMEA tree defined yet.\n");
    }
    out
}

/// Suggest missing failure modes / causes for the project.
pub fn suggest_modes(
    provider: &dyn Provider,
    redactor: &mut Redactor,
    snapshot: &ProjectSnapshot,
) -> Result<FailureModeSuggestions, HarnessError> {
    let state = render_snapshot(redactor, snapshot);
    let user = format!(
        "Suggest additional failure modes and causes this FMEA is missing. Rules:\n\
         - Each suggestion targets an EXISTING function id; reference components by the exact \
           identifiers listed.\n\
         - Use standard failure-mode distributions for the share values (open/short/parameter \
           change etc.).\n\
         - severity_hint and detection_hint are 1-10 advisory values; a human will re-judge.\n\
         - Give each suggestion a unique short id (S1, S2, ...).\n\
         - Do not repeat causes that already exist.\n\n{state}"
    );
    let result: FailureModeSuggestions = validated(
        provider,
        CompletionRequest {
            system: SYSTEM.into(),
            user,
            schema: failure_mode_schema(),
        },
        "failure-mode-suggestions",
    )?;
    Ok(FailureModeSuggestions {
        suggestions: result
            .suggestions
            .into_iter()
            .map(|mut s| {
                for c in &mut s.components {
                    c.reference = redactor.resolve(&c.reference);
                }
                s
            })
            .collect(),
    })
}

/// Critique the FMEA's coverage. `deterministic_gaps` is computed in plain
/// code by the caller (components never linked, functions without modes,
/// modes without causes) and given to the model as ground truth — the model
/// adds engineering judgment on top, it does not re-derive bookkeeping.
pub fn critique(
    provider: &dyn Provider,
    redactor: &mut Redactor,
    snapshot: &ProjectSnapshot,
    deterministic_gaps: &[String],
) -> Result<CoverageCritique, HarnessError> {
    let state = render_snapshot(redactor, snapshot);
    let gaps = if deterministic_gaps.is_empty() {
        "none".to_string()
    } else {
        deterministic_gaps.join("\n")
    };
    let user = format!(
        "Critique the coverage of this FMEA: what is missing, weakly analysed, or \
         inconsistent? Consider unlinked components, single-cause modes that likely have \
         more causes, detection blind spots (high-RPN paths with no detection control), \
         and severity assignments that look inconsistent across similar effects.\n\n\
         Deterministic bookkeeping gaps (already verified, include them as findings):\n{gaps}\n\n{state}"
    );
    validated(
        provider,
        CompletionRequest {
            system: SYSTEM.into(),
            user,
            schema: critique_schema(),
        },
        "coverage-critique",
    )
}

// ------------------------------------------------------- human approval step

/// Merge explicitly accepted suggestions into the FMEA definition. This is
/// the ONLY path from suggestion to project content, it requires the ids
/// the human chose, and every merged row carries
/// `Provenance::AiSuggestedAccepted`.
pub fn accept_suggestions(
    fmea: &mut FmeaDefinition,
    suggestions: &FailureModeSuggestions,
    accepted_ids: &[String],
) -> Result<Vec<String>, HarnessError> {
    let mut merged = Vec::new();
    for id in accepted_ids {
        let s = suggestions
            .suggestions
            .iter()
            .find(|s| &s.id == id)
            .ok_or_else(|| HarnessError::UnknownSuggestion(id.clone()))?;

        // Find or create the failure mode under the target function.
        let mode_id = match fmea
            .failure_modes
            .iter()
            .find(|m| m.function_id == s.function_id && m.name == s.mode_name)
        {
            Some(m) => m.id.clone(),
            None => {
                let mode_id = format!("{}.AI-{}", s.function_id, s.id);
                fmea.failure_modes.push(FailureMode {
                    id: mode_id.clone(),
                    function_id: s.function_id.clone(),
                    name: s.mode_name.clone(),
                    effect: s.effect.clone(),
                    severity: Rating(s.severity_hint.clamp(1, 10)),
                });
                mode_id
            }
        };

        let cause_id = format!("{mode_id}.C-{}", s.id);
        fmea.causes.push(Cause {
            id: cause_id.clone(),
            mode_id,
            name: s.cause_name.clone(),
            components: s
                .components
                .iter()
                .map(|c| ComponentShare {
                    reference: c.reference.clone(),
                    share: c.share,
                })
                .collect(),
            prevention_control: String::new(),
            detection_control: String::new(),
            detection: Rating(s.detection_hint.clamp(1, 10)),
            provenance: Provenance::AiSuggestedAccepted,
            fmeda: None,
        });
        merged.push(cause_id);
    }
    Ok(merged)
}
