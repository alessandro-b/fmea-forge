//! Confidentiality enforcement at the harness boundary (brief §2.5).
//!
//! Every piece of project data that could reach a prompt goes through a
//! [`Redactor`] built from the project's confidentiality level. The
//! enforcement lives HERE, not in the UI or the prompt builders: advisor
//! code can only obtain project text through this module.
//!
//! | Level      | What leaves the machine                                      |
//! |------------|--------------------------------------------------------------|
//! | Open       | Full data (references, descriptions, names)                  |
//! | Restricted | Generic categories only: pseudonymized references (CAT-n),   |
//! |            | family/subtype codes; free text (descriptions, names,        |
//! |            | effects) is DROPPED, never sent                              |
//! | Sealed     | Nothing — the harness refuses to run                         |

use std::collections::BTreeMap;

use model::project::Confidentiality;

use crate::error::HarnessError;

pub struct Redactor {
    level: Confidentiality,
    /// pseudonym → real reference (kept locally to translate suggestions
    /// back; never serialized into prompts).
    reverse: BTreeMap<String, String>,
    /// real reference → pseudonym.
    forward: BTreeMap<String, String>,
}

impl Redactor {
    /// Fails immediately for `Sealed` projects — no harness call can even
    /// construct its inputs.
    pub fn new(level: Confidentiality) -> Result<Redactor, HarnessError> {
        if matches!(level, Confidentiality::Sealed) {
            return Err(HarnessError::Sealed);
        }
        Ok(Redactor {
            level,
            reverse: BTreeMap::new(),
            forward: BTreeMap::new(),
        })
    }

    pub fn is_restricted(&self) -> bool {
        matches!(self.level, Confidentiality::Restricted)
    }

    /// Redact a component reference. Open: unchanged. Restricted: a stable
    /// per-category pseudonym (`<family>-<n>`), memorized for translation
    /// back via [`Redactor::resolve`].
    pub fn reference(&mut self, real: &str, family_code: &str) -> String {
        match self.level {
            Confidentiality::Open => real.to_string(),
            Confidentiality::Restricted => {
                if let Some(p) = self.forward.get(real) {
                    return p.clone();
                }
                let n = self.forward.len() + 1;
                let pseudonym = format!("{family_code}-{n}");
                self.forward.insert(real.to_string(), pseudonym.clone());
                self.reverse.insert(pseudonym.clone(), real.to_string());
                pseudonym
            }
            Confidentiality::Sealed => unreachable!("Redactor cannot be built for Sealed"),
        }
    }

    /// Redact free text (descriptions, function names, effects — anything
    /// that may embed part numbers, net names or customer strings).
    /// Restricted drops it entirely.
    pub fn free_text(&self, text: &str) -> String {
        match self.level {
            Confidentiality::Open => text.to_string(),
            Confidentiality::Restricted => String::new(),
            Confidentiality::Sealed => unreachable!("Redactor cannot be built for Sealed"),
        }
    }

    /// Translate a (possibly pseudonymized) reference in a model response
    /// back to the real one. Unknown pseudonyms pass through unchanged so
    /// the reviewer sees exactly what the model said.
    pub fn resolve(&self, name: &str) -> String {
        self.reverse
            .get(name)
            .cloned()
            .unwrap_or_else(|| name.to_string())
    }
}

pub fn parse_confidentiality(s: &str) -> Confidentiality {
    match s.to_ascii_lowercase().as_str() {
        "restricted" => Confidentiality::Restricted,
        "sealed" => Confidentiality::Sealed,
        _ => Confidentiality::Open,
    }
}
