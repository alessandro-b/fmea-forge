//! Project-level metadata (brief sections 2.5 and 0).

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

/// Confidentiality classification, enforced at the AI-harness boundary from
/// Phase 3 on (brief section 2.5). Present in the schema from day one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum Confidentiality {
    #[default]
    Open,
    /// Harness may send only generic component categories.
    Restricted,
    /// Harness disabled entirely.
    Sealed,
}

/// Validation status of the computation engine backing this project
/// (brief section 0 escalation schema). The Phase-1 engine ships `Validated`
/// because the prerequisite gate is satisfied: FIDES 2009 guide on file,
/// 33 approved golden cases (000-032), and the golden suite green.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum ValidationStatus {
    Validated,
    Unvalidated,
}

/// Project metadata stamped into every report.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct ProjectMeta {
    pub name: String,
    pub confidentiality: Confidentiality,
    pub validation_status: ValidationStatus,
}
