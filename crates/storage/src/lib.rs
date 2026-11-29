//! storage — SQLite persistence for fmea-forge projects (Phase 2,
//! brief §2.4). One project = one local `.db` file; raw input documents are
//! stored verbatim next to the structured data so every computed number
//! stays traceable to the exact inputs that produced it.
//!
//! Schema versioning uses `PRAGMA user_version`; [`Store::open`] migrates
//! forward automatically and refuses databases newer than it understands.

mod schema;

use std::collections::BTreeMap;
use std::path::Path;

use fides_core::SystemPrediction;
use fmea_core::FmeaResults;
use model::fmea::{
    Cause, ComponentShare, FailureMode, FmeaDefinition, Function, FunctionalBlock,
    OccurrenceMapping, Provenance, Rating,
};
use model::project::Confidentiality;
use model::units::Fit;
use rusqlite::{params, Connection};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("database error: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("database schema version {found} is newer than this build supports ({supported})")]
    SchemaTooNew { found: i64, supported: i64 },
    #[error("missing {0} — import it first")]
    Missing(&'static str),
}

/// Kinds of raw documents stored verbatim for traceability.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocumentKind {
    BomCsv,
    ProfileYaml,
    FmeaYaml,
}

impl DocumentKind {
    fn key(self) -> &'static str {
        match self {
            DocumentKind::BomCsv => "bom_csv",
            DocumentKind::ProfileYaml => "profile_yaml",
            DocumentKind::FmeaYaml => "fmea_yaml",
        }
    }
}

pub struct Store {
    conn: Connection,
}

/// Persisted cause result: (λ [FIT], ppm over life, occurrence, RPN).
pub type CauseResultRow = (f64, f64, u8, u32);
/// Persisted mode result: (λ [FIT], occurrence, max RPN).
pub type ModeResultRow = (f64, u8, u32);

/// One persisted component-λ row (mirrors the report columns).
#[derive(Debug, Clone, PartialEq)]
pub struct LambdaRow {
    pub reference: String,
    pub quantity: u32,
    pub lambda_unit: f64,
    pub lambda_total: f64,
    pub thermal: f64,
    pub thermal_cycling: f64,
    pub mechanical: f64,
    pub humidity: f64,
    pub thermo_electrical: f64,
    pub chemical: f64,
    pub electrical: f64,
    pub limited_life: bool,
}

impl Store {
    /// Open (creating if needed) and migrate a project database.
    pub fn open(path: &Path) -> Result<Store, StorageError> {
        let conn = Connection::open(path)?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        schema::migrate(&conn)?;
        Ok(Store { conn })
    }

    // ------------------------------------------------------------- project

    pub fn set_project(
        &self,
        name: &str,
        confidentiality: Confidentiality,
    ) -> Result<(), StorageError> {
        let c = match confidentiality {
            Confidentiality::Open => "open",
            Confidentiality::Restricted => "restricted",
            Confidentiality::Sealed => "sealed",
        };
        self.set_meta("project_name", name)?;
        self.set_meta("confidentiality", c)?;
        self.set_meta("engine_version", fides_core::ENGINE_VERSION)?;
        self.set_meta("guide_edition", fides_core::GUIDE_EDITION)?;
        Ok(())
    }

    pub fn set_meta(&self, key: &str, value: &str) -> Result<(), StorageError> {
        self.conn.execute(
            "INSERT INTO meta(key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    pub fn meta(&self, key: &str) -> Result<Option<String>, StorageError> {
        let mut stmt = self.conn.prepare("SELECT value FROM meta WHERE key = ?1")?;
        let mut rows = stmt.query(params![key])?;
        Ok(match rows.next()? {
            Some(row) => Some(row.get(0)?),
            None => None,
        })
    }

    // ----------------------------------------------------------- documents

    pub fn store_document(&self, kind: DocumentKind, content: &str) -> Result<(), StorageError> {
        self.conn.execute(
            "INSERT INTO document(kind, content) VALUES (?1, ?2)
             ON CONFLICT(kind) DO UPDATE SET content = excluded.content",
            params![kind.key(), content],
        )?;
        Ok(())
    }

    pub fn document(&self, kind: DocumentKind) -> Result<Option<String>, StorageError> {
        let mut stmt = self
            .conn
            .prepare("SELECT content FROM document WHERE kind = ?1")?;
        let mut rows = stmt.query(params![kind.key()])?;
        Ok(match rows.next()? {
            Some(row) => Some(row.get(0)?),
            None => None,
        })
    }

    // -------------------------------------------------------- λ results

    /// Replace the stored per-component λ results with a fresh computation.
    pub fn store_lambda_results(&mut self, system: &SystemPrediction) -> Result<(), StorageError> {
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM component_lambda", [])?;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO component_lambda(reference, quantity, lambda_unit, lambda_total,
                    thermal, thermal_cycling, mechanical, humidity, thermo_electrical,
                    chemical, electrical, limited_life)
                 VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)",
            )?;
            for (reference, p) in &system.components {
                let quantity =
                    (p.lambda_total.value() / p.lambda_unit.value().max(f64::MIN_POSITIVE)).round();
                stmt.execute(params![
                    reference,
                    quantity as i64,
                    p.lambda_unit.value(),
                    p.lambda_total.value(),
                    p.breakdown.thermal.value(),
                    p.breakdown.thermal_cycling.value(),
                    p.breakdown.mechanical.value(),
                    p.breakdown.humidity.value(),
                    p.breakdown.thermo_electrical.value(),
                    p.breakdown.chemical.value(),
                    p.breakdown.electrical.value(),
                    p.limited_life as i64,
                ])?;
            }
        }
        tx.commit()?;
        self.set_meta(
            "lambda_system_fit",
            &system.lambda_system.value().to_string(),
        )?;
        Ok(())
    }

    pub fn lambda_rows(&self) -> Result<Vec<LambdaRow>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT reference, quantity, lambda_unit, lambda_total, thermal, thermal_cycling,
                    mechanical, humidity, thermo_electrical, chemical, electrical, limited_life
             FROM component_lambda ORDER BY rowid",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok(LambdaRow {
                    reference: r.get(0)?,
                    quantity: r.get::<_, i64>(1)? as u32,
                    lambda_unit: r.get(2)?,
                    lambda_total: r.get(3)?,
                    thermal: r.get(4)?,
                    thermal_cycling: r.get(5)?,
                    mechanical: r.get(6)?,
                    humidity: r.get(7)?,
                    thermo_electrical: r.get(8)?,
                    chemical: r.get(9)?,
                    electrical: r.get(10)?,
                    limited_life: r.get::<_, i64>(11)? != 0,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    /// λ_total per reference, the input the FMEA derivation consumes.
    pub fn lambda_totals(&self) -> Result<BTreeMap<String, Fit>, StorageError> {
        Ok(self
            .lambda_rows()?
            .into_iter()
            .map(|r| (r.reference, Fit(r.lambda_total)))
            .collect())
    }

    // ------------------------------------------------------ FMEA definition

    /// Replace the stored FMEA tree with a fresh definition.
    pub fn store_fmea_definition(&mut self, d: &FmeaDefinition) -> Result<(), StorageError> {
        let tx = self.conn.transaction()?;
        for table in [
            "cause_component",
            "cause_result",
            "mode_result",
            "cause",
            "failure_mode",
            "function",
            "block",
            "occurrence_mapping",
        ] {
            tx.execute(&format!("DELETE FROM {table}"), [])?;
        }
        for b in &d.blocks {
            tx.execute(
                "INSERT INTO block(id, name, description) VALUES (?1, ?2, ?3)",
                params![b.id, b.name, b.description],
            )?;
        }
        for f in &d.functions {
            tx.execute(
                "INSERT INTO function(id, block_id, name) VALUES (?1, ?2, ?3)",
                params![f.id, f.block_id, f.name],
            )?;
        }
        for m in &d.failure_modes {
            tx.execute(
                "INSERT INTO failure_mode(id, function_id, name, effect, severity)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    m.id,
                    m.function_id,
                    m.name,
                    m.effect,
                    i64::from(m.severity.0)
                ],
            )?;
        }
        for c in &d.causes {
            let provenance = match c.provenance {
                Provenance::Human => "human",
                Provenance::AiSuggestedAccepted => "ai_suggested_accepted",
                Provenance::DerivedFromLambda => "derived_from_lambda",
            };
            tx.execute(
                "INSERT INTO cause(id, mode_id, name, prevention_control, detection_control,
                                   detection, provenance)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    c.id,
                    c.mode_id,
                    c.name,
                    c.prevention_control,
                    c.detection_control,
                    i64::from(c.detection.0),
                    provenance
                ],
            )?;
            for link in &c.components {
                tx.execute(
                    "INSERT INTO cause_component(cause_id, reference, share) VALUES (?1, ?2, ?3)",
                    params![c.id, link.reference, link.share],
                )?;
            }
        }
        for &(class, ppm) in &d.occurrence_mapping.thresholds {
            tx.execute(
                "INSERT INTO occurrence_mapping(class, min_ppm) VALUES (?1, ?2)",
                params![i64::from(class), ppm],
            )?;
        }
        tx.commit()?;
        self.set_meta(
            "service_life_hours",
            &d.occurrence_mapping.service_life_hours.to_string(),
        )?;
        self.set_meta("occurrence_mapping_source", &d.occurrence_mapping.source)?;
        Ok(())
    }

    /// Load the FMEA tree back into the domain form.
    pub fn load_fmea_definition(&self) -> Result<FmeaDefinition, StorageError> {
        let service_life_hours = self
            .meta("service_life_hours")?
            .and_then(|s| s.parse().ok())
            .ok_or(StorageError::Missing(
                "FMEA definition (occurrence mapping)",
            ))?;
        let source = self.meta("occurrence_mapping_source")?.unwrap_or_default();

        let mut stmt = self
            .conn
            .prepare("SELECT class, min_ppm FROM occurrence_mapping ORDER BY class DESC")?;
        let thresholds = stmt
            .query_map([], |r| Ok((r.get::<_, i64>(0)? as u8, r.get::<_, f64>(1)?)))?
            .collect::<Result<Vec<_>, _>>()?;

        let mut stmt = self
            .conn
            .prepare("SELECT id, name, description FROM block ORDER BY rowid")?;
        let blocks = stmt
            .query_map([], |r| {
                Ok(FunctionalBlock {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    description: r.get(2)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        let mut stmt = self
            .conn
            .prepare("SELECT id, block_id, name FROM function ORDER BY rowid")?;
        let functions = stmt
            .query_map([], |r| {
                Ok(Function {
                    id: r.get(0)?,
                    block_id: r.get(1)?,
                    name: r.get(2)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        let mut stmt = self.conn.prepare(
            "SELECT id, function_id, name, effect, severity FROM failure_mode ORDER BY rowid",
        )?;
        let failure_modes = stmt
            .query_map([], |r| {
                Ok(FailureMode {
                    id: r.get(0)?,
                    function_id: r.get(1)?,
                    name: r.get(2)?,
                    effect: r.get(3)?,
                    severity: Rating(r.get::<_, i64>(4)? as u8),
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        let mut stmt = self.conn.prepare(
            "SELECT id, mode_id, name, prevention_control, detection_control, detection, provenance
             FROM cause ORDER BY rowid",
        )?;
        let mut causes = stmt
            .query_map([], |r| {
                let provenance = match r.get::<_, String>(6)?.as_str() {
                    "ai_suggested_accepted" => Provenance::AiSuggestedAccepted,
                    "derived_from_lambda" => Provenance::DerivedFromLambda,
                    _ => Provenance::Human,
                };
                Ok(Cause {
                    id: r.get(0)?,
                    mode_id: r.get(1)?,
                    name: r.get(2)?,
                    components: Vec::new(),
                    prevention_control: r.get(3)?,
                    detection_control: r.get(4)?,
                    detection: Rating(r.get::<_, i64>(5)? as u8),
                    provenance,
                    fmeda: None,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        let mut stmt = self
            .conn
            .prepare("SELECT cause_id, reference, share FROM cause_component ORDER BY rowid")?;
        let links = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    ComponentShare {
                        reference: r.get(1)?,
                        share: r.get(2)?,
                    },
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        for (cause_id, link) in links {
            if let Some(c) = causes.iter_mut().find(|c| c.id == cause_id) {
                c.components.push(link);
            }
        }

        Ok(FmeaDefinition {
            schema: "fmea/v1".into(),
            fmeda: None,
            occurrence_mapping: OccurrenceMapping {
                service_life_hours,
                thresholds,
                source,
            },
            blocks,
            functions,
            failure_modes,
            causes,
        })
    }

    // -------------------------------------------------------- FMEA results

    pub fn store_fmea_results(&mut self, results: &FmeaResults) -> Result<(), StorageError> {
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM cause_result", [])?;
        tx.execute("DELETE FROM mode_result", [])?;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO cause_result(cause_id, lambda, ppm, occurrence, rpn)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
            )?;
            for c in &results.causes {
                stmt.execute(params![
                    c.cause_id,
                    c.lambda.value(),
                    c.probability_ppm,
                    i64::from(c.occurrence),
                    i64::from(c.rpn)
                ])?;
            }
            let mut stmt = tx.prepare(
                "INSERT INTO mode_result(mode_id, lambda, occurrence, max_rpn)
                 VALUES (?1, ?2, ?3, ?4)",
            )?;
            for m in &results.modes {
                stmt.execute(params![
                    m.mode_id,
                    m.lambda.value(),
                    i64::from(m.occurrence),
                    i64::from(m.max_rpn)
                ])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// (cause_id → (lambda, ppm, occurrence, rpn)) for export.
    pub fn cause_results(&self) -> Result<BTreeMap<String, CauseResultRow>, StorageError> {
        let mut stmt = self
            .conn
            .prepare("SELECT cause_id, lambda, ppm, occurrence, rpn FROM cause_result")?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    (
                        r.get::<_, f64>(1)?,
                        r.get::<_, f64>(2)?,
                        r.get::<_, i64>(3)? as u8,
                        r.get::<_, i64>(4)? as u32,
                    ),
                ))
            })?
            .collect::<Result<BTreeMap<_, _>, _>>()?;
        Ok(rows)
    }

    // ------------------------------------------------------ FMEDA results

    /// Replace the stored FMEDA metrics.
    pub fn store_fmeda_result(&self, r: &fmea_core::FmedaResult) -> Result<(), StorageError> {
        let (asil, spfm_pass, lfm_pass, pmhf_pass) = match &r.targets {
            Some(t) => {
                let asil = match t.asil {
                    model::fmea::Asil::B => "B",
                    model::fmea::Asil::C => "C",
                    model::fmea::Asil::D => "D",
                };
                (
                    Some(asil),
                    Some(t.spfm_pass as i64),
                    Some(t.lfm_pass as i64),
                    Some(t.pmhf_pass as i64),
                )
            }
            None => (None, None, None, None),
        };
        self.conn.execute(
            "INSERT INTO fmeda_result(id, lambda_item, classified, unclassified, du, dd,
                su_latent, sd_detected, rhf, spfm, lfm_iso, lfm_simplified, pmhf_per_hour,
                dual_point_pairs, asil, spfm_pass, lfm_pass, pmhf_pass)
             VALUES (1,?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17)
             ON CONFLICT(id) DO UPDATE SET
                lambda_item=excluded.lambda_item, classified=excluded.classified,
                unclassified=excluded.unclassified, du=excluded.du, dd=excluded.dd,
                su_latent=excluded.su_latent, sd_detected=excluded.sd_detected,
                rhf=excluded.rhf, spfm=excluded.spfm, lfm_iso=excluded.lfm_iso,
                lfm_simplified=excluded.lfm_simplified, pmhf_per_hour=excluded.pmhf_per_hour,
                dual_point_pairs=excluded.dual_point_pairs, asil=excluded.asil,
                spfm_pass=excluded.spfm_pass, lfm_pass=excluded.lfm_pass,
                pmhf_pass=excluded.pmhf_pass",
            params![
                r.lambda_item.value(),
                r.classified.value(),
                r.unclassified.value(),
                r.du.value(),
                r.dd.value(),
                r.su_latent.value(),
                r.sd_detected.value(),
                r.rhf.value(),
                r.spfm,
                r.lfm_iso,
                r.lfm_simplified,
                r.pmhf_per_hour,
                r.dual_point_pairs as i64,
                asil,
                spfm_pass,
                lfm_pass,
                pmhf_pass
            ],
        )?;
        Ok(())
    }

    /// Load the stored FMEDA metrics as (column name → value) plus the
    /// target flags, if a computation was stored.
    #[allow(clippy::type_complexity)]
    pub fn fmeda_result(
        &self,
    ) -> Result<Option<(BTreeMap<String, f64>, Option<(String, bool, bool, bool)>)>, StorageError>
    {
        let mut stmt = self.conn.prepare(
            "SELECT lambda_item, classified, unclassified, du, dd, su_latent, sd_detected,
                    rhf, spfm, lfm_iso, lfm_simplified, pmhf_per_hour, dual_point_pairs,
                    asil, spfm_pass, lfm_pass, pmhf_pass
             FROM fmeda_result WHERE id = 1",
        )?;
        let mut rows = stmt.query([])?;
        let Some(row) = rows.next()? else {
            return Ok(None);
        };
        let names = [
            "lambda_item",
            "classified",
            "unclassified",
            "du",
            "dd",
            "su_latent",
            "sd_detected",
            "rhf",
            "spfm",
            "lfm_iso",
            "lfm_simplified",
            "pmhf_per_hour",
            "dual_point_pairs",
        ];
        let mut values = BTreeMap::new();
        for (i, name) in names.iter().enumerate() {
            values.insert(name.to_string(), row.get::<_, f64>(i)?);
        }
        let targets = match row.get::<_, Option<String>>(13)? {
            Some(asil) => Some((
                asil,
                row.get::<_, i64>(14)? != 0,
                row.get::<_, i64>(15)? != 0,
                row.get::<_, i64>(16)? != 0,
            )),
            None => None,
        };
        Ok(Some((values, targets)))
    }

    /// (mode_id → (lambda, occurrence, max_rpn)) for export.
    pub fn mode_results(&self) -> Result<BTreeMap<String, ModeResultRow>, StorageError> {
        let mut stmt = self
            .conn
            .prepare("SELECT mode_id, lambda, occurrence, max_rpn FROM mode_result")?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    (
                        r.get::<_, f64>(1)?,
                        r.get::<_, i64>(2)? as u8,
                        r.get::<_, i64>(3)? as u32,
                    ),
                ))
            })?
            .collect::<Result<BTreeMap<_, _>, _>>()?;
        Ok(rows)
    }
}
