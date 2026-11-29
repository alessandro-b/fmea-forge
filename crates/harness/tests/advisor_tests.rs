//! Harness tests — all against `MockProvider`: no test touches the
//! network. Coverage: confidentiality enforcement (the load-bearing
//! guarantee), contract validation with retry, and the human-approval
//! merge with provenance.

use harness::advisor::{self, ProjectSnapshot, RawBomLine};
use harness::contracts::*;
use harness::redaction::Redactor;
use harness::{HarnessError, MockProvider};
use model::fmea::*;
use model::project::Confidentiality;

fn tiny_fmea() -> FmeaDefinition {
    FmeaDefinition {
        schema: "fmea/v1".into(),
        fmeda: None,
        occurrence_mapping: OccurrenceMapping {
            service_life_hours: 131_400.0,
            thresholds: (2..=10)
                .rev()
                .map(|c: i32| (c as u8, 10f64.powi(c)))
                .collect(),
            source: "test".into(),
        },
        blocks: vec![FunctionalBlock {
            id: "B1".into(),
            name: "Power supply SECRET-PROJECT-X".into(),
            description: String::new(),
        }],
        functions: vec![Function {
            id: "F1".into(),
            block_id: "B1".into(),
            name: "Provide 5V".into(),
        }],
        failure_modes: vec![FailureMode {
            id: "M1".into(),
            function_id: "F1".into(),
            name: "No output".into(),
            effect: "System dead".into(),
            severity: Rating(8),
        }],
        causes: vec![Cause {
            id: "C1".into(),
            mode_id: "M1".into(),
            name: "Capacitor short".into(),
            components: vec![ComponentShare {
                reference: "C-CUSTOMER-42".into(),
                share: 0.5,
            }],
            prevention_control: String::new(),
            detection_control: String::new(),
            detection: Rating(4),
            provenance: Provenance::Human,
            fmeda: None,
        }],
    }
}

fn snapshot_components() -> Vec<(String, String, String)> {
    vec![
        ("C-CUSTOMER-42".into(), "ECAC".into(), "ECAC_02".into()),
        ("U-PARTNO-99".into(), "ECIC".into(), "ECIC_06".into()),
    ]
}

/// Sealed projects cannot even construct the redactor — the harness is off.
#[test]
fn sealed_disables_the_harness() {
    assert!(matches!(
        Redactor::new(Confidentiality::Sealed),
        Err(HarnessError::Sealed)
    ));
}

/// Restricted: no real reference, block name, or customer string may appear
/// in any prompt; pseudonyms in the answer translate back to real refs.
#[test]
fn restricted_redacts_everything_sensitive() {
    let provider = MockProvider::with_responses(vec![
        r#"{"suggestions": [{"id": "S1", "function_id": "F1", "mode_name": "Drift",
             "effect": "", "severity_hint": 5, "cause_name": "Aging",
             "components": [{"reference": "ECAC-1", "share": 0.12}],
             "detection_hint": 6, "rationale": "aluminium wear-out"}]}"#,
    ]);
    let mut redactor = Redactor::new(Confidentiality::Restricted).unwrap();
    let fmea = tiny_fmea();
    let snapshot = ProjectSnapshot {
        components: snapshot_components(),
        fmea: Some(&fmea),
    };

    let result = advisor::suggest_modes(&provider, &mut redactor, &snapshot).unwrap();

    // The prompt never contains the sensitive strings.
    let seen = provider.seen.borrow();
    let full_prompt = format!("{}{}", seen[0].0, seen[0].1);
    for secret in [
        "C-CUSTOMER-42",
        "U-PARTNO-99",
        "SECRET-PROJECT-X",
        "Capacitor short",
    ] {
        assert!(!full_prompt.contains(secret), "prompt leaked '{secret}'");
    }
    // Family codes (generic categories) are allowed and present.
    assert!(full_prompt.contains("ECAC"));

    // The pseudonym in the model's answer resolves back to the real ref.
    assert_eq!(
        result.suggestions[0].components[0].reference,
        "C-CUSTOMER-42"
    );
}

/// Open sends full data (references and names included).
#[test]
fn open_sends_full_data() {
    let provider = MockProvider::with_responses(vec![r#"{"suggestions": []}"#]);
    let mut redactor = Redactor::new(Confidentiality::Open).unwrap();
    let fmea = tiny_fmea();
    let snapshot = ProjectSnapshot {
        components: snapshot_components(),
        fmea: Some(&fmea),
    };
    advisor::suggest_modes(&provider, &mut redactor, &snapshot).unwrap();
    let seen = provider.seen.borrow();
    assert!(seen[0].1.contains("C-CUSTOMER-42"));
    assert!(seen[0].1.contains("Power supply SECRET-PROJECT-X"));
}

/// Classification under Restricted is refused: descriptions are the signal
/// and they may not leave the machine.
#[test]
fn restricted_refuses_classification() {
    let provider = MockProvider::with_responses(vec![]);
    let mut redactor = Redactor::new(Confidentiality::Restricted).unwrap();
    let lines = vec![RawBomLine {
        reference: "C1".into(),
        description: "100nF X7R 0603".into(),
    }];
    assert!(advisor::classify_bom(&provider, &mut redactor, &lines).is_err());
    assert!(
        provider.seen.borrow().is_empty(),
        "nothing may reach the provider"
    );
}

/// An invalid first response triggers one retry with the parse error; a
/// valid second response succeeds.
#[test]
fn contract_retry_then_success() {
    let provider = MockProvider::with_responses(vec![
        "not json at all",
        r#"{"items": [{"reference": "C1", "family": "ECCC", "subtype": "ECCC_03",
             "appendix": "", "confidence": "high", "rationale": "ceramic 100nF"}]}"#,
    ]);
    let mut redactor = Redactor::new(Confidentiality::Open).unwrap();
    let lines = vec![RawBomLine {
        reference: "C1".into(),
        description: "100nF X7R 0603".into(),
    }];
    let result = advisor::classify_bom(&provider, &mut redactor, &lines).unwrap();
    assert_eq!(result.items[0].family, "ECCC");
    // The retry prompt carried the validation feedback.
    let seen = provider.seen.borrow();
    assert_eq!(seen.len(), 2);
    assert!(seen[1].1.contains("failed validation"));
}

/// Two invalid responses → typed contract violation.
#[test]
fn contract_violation_after_two_failures() {
    let provider = MockProvider::with_responses(vec!["nope", "still nope"]);
    let mut redactor = Redactor::new(Confidentiality::Open).unwrap();
    let lines = vec![RawBomLine {
        reference: "C1".into(),
        description: "cap".into(),
    }];
    assert!(matches!(
        advisor::classify_bom(&provider, &mut redactor, &lines),
        Err(HarnessError::ContractViolation { .. })
    ));
}

/// The human-approval merge: accepted ids become causes with
/// `AiSuggestedAccepted` provenance; new modes are created only when no
/// matching (function, name) mode exists; unknown ids are typed errors.
#[test]
fn accept_merges_with_provenance() {
    let suggestions = FailureModeSuggestions {
        suggestions: vec![
            SuggestedCause {
                id: "S1".into(),
                function_id: "F1".into(),
                mode_name: "No output".into(), // existing mode M1
                effect: "ignored".into(),
                severity_hint: 9,
                cause_name: "Solder joint fatigue".into(),
                components: vec![SuggestedShare {
                    reference: "C-CUSTOMER-42".into(),
                    share: 0.2,
                }],
                detection_hint: 5,
                rationale: "thermal cycling".into(),
            },
            SuggestedCause {
                id: "S2".into(),
                function_id: "F1".into(),
                mode_name: "Output drift".into(), // new mode
                effect: "Out-of-spec rail".into(),
                severity_hint: 6,
                cause_name: "Capacitance loss".into(),
                components: vec![SuggestedShare {
                    reference: "C-CUSTOMER-42".into(),
                    share: 0.12,
                }],
                detection_hint: 7,
                rationale: "aluminium aging".into(),
            },
        ],
    };

    let mut fmea = tiny_fmea();
    let merged =
        advisor::accept_suggestions(&mut fmea, &suggestions, &["S1".into(), "S2".into()]).unwrap();
    assert_eq!(merged.len(), 2);

    // S1 attached to the existing mode M1; S2 created a new mode.
    assert_eq!(fmea.failure_modes.len(), 2);
    let s1 = fmea
        .causes
        .iter()
        .find(|c| c.name == "Solder joint fatigue")
        .unwrap();
    assert_eq!(s1.mode_id, "M1");
    assert_eq!(s1.provenance, Provenance::AiSuggestedAccepted);
    let s2 = fmea
        .causes
        .iter()
        .find(|c| c.name == "Capacitance loss")
        .unwrap();
    assert!(s2.mode_id.starts_with("F1.AI-"));
    assert_eq!(s2.provenance, Provenance::AiSuggestedAccepted);

    // Human-authored content is untouched.
    assert_eq!(
        fmea.causes
            .iter()
            .filter(|c| c.provenance == Provenance::Human)
            .count(),
        1
    );

    // Unknown id → typed error, no partial merge.
    let mut fresh = tiny_fmea();
    assert!(matches!(
        advisor::accept_suggestions(&mut fresh, &suggestions, &["S9".into()]),
        Err(HarnessError::UnknownSuggestion(_))
    ));
}
