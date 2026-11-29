//! BOM CSV parsing (Phase-1 input format; see README "BOM format").
//!
//! One row per component. Family/subtype selection uses the Guide/reference
//! catalogue codes (`ECRE_06`, ...), the same vocabulary as the golden
//! files, so a BOM can be assembled directly from the Guide's appendix.
//! Per-phase columns accept either a single value (applies to every phase)
//! or a `;`-separated list with one value per profile phase.
//!
//! The parser only maps text to the `model` types; every numeric/domain
//! validation stays in the engine (typed errors).

use std::path::Path;

use model::component::*;
use model::profile::MissionProfile;
use model::units::{Celsius, DeltaT};
use serde::Deserialize;

/// Raw CSV row. Empty cells deserialize as `None`.
#[derive(Debug, Deserialize)]
pub struct BomRow {
    pub reference: String,
    pub family: String,
    #[serde(default)]
    pub subtype: Option<String>,
    /// Secondary catalogue code: chip (IC/ASIC/DS/LED), case (opto),
    /// data row (tantalum), load/protection (relay/switch), class (PCB),
    /// connection technology (connector).
    #[serde(default)]
    pub appendix: Option<String>,
    pub placement: String,
    pub quantity: u32,
    #[serde(default)]
    pub qa_manufacturer: Option<u8>,
    #[serde(default)]
    pub qa_component: Option<u8>,
    #[serde(default)]
    pub ra_component: Option<u8>,
    #[serde(default)]
    pub epsilon: Option<u8>,
    #[serde(default)]
    pub pins: Option<u32>,
    #[serde(default)]
    pub elements: Option<u32>,
    #[serde(default)]
    pub network_size: Option<u32>,
    #[serde(default)]
    pub layers: Option<u32>,
    #[serde(default)]
    pub connections: Option<u32>,
    #[serde(default)]
    pub contacts: Option<u32>,
    #[serde(default)]
    pub mating_cycles_per_year: Option<f64>,
    #[serde(default)]
    pub t_max_manufacturer_c: Option<f64>,
    #[serde(default)]
    pub n_dt: Option<u32>,
    #[serde(default)]
    pub n_st: Option<u32>,
    #[serde(default)]
    pub switch_type: Option<String>,
    #[serde(default)]
    pub pi_process_asic: Option<f64>,
    // Per-phase capable columns (single value or `;`-separated list):
    #[serde(default)]
    pub rise_c: Option<String>,
    #[serde(default)]
    pub p_ratio: Option<String>,
    #[serde(default)]
    pub v_ratio: Option<String>,
    #[serde(default)]
    pub i_ratio: Option<String>,
    #[serde(default)]
    pub u_ratio: Option<String>,
    #[serde(default)]
    pub manoeuvres_per_hour: Option<String>,
    #[serde(default)]
    pub i_out_ratio: Option<String>,
}

fn err(reference: &str, msg: impl std::fmt::Display) -> String {
    format!("BOM '{reference}': {msg}")
}

/// Parse a per-phase column: `""`/absent → fallback; `x` → uniform;
/// `a;b;c` → one value per phase (length checked).
fn per_phase(
    reference: &str,
    column: &'static str,
    cell: &Option<String>,
    phases: usize,
    fallback: f64,
) -> Result<PerPhase<f64>, String> {
    let Some(text) = cell.as_deref().map(str::trim).filter(|t| !t.is_empty()) else {
        return Ok(PerPhase::uniform(fallback));
    };
    let parts: Vec<&str> = text.split(';').map(str::trim).collect();
    let parse = |s: &str| {
        s.parse::<f64>().map_err(|_| {
            err(
                reference,
                format!("column '{column}': '{s}' is not a number"),
            )
        })
    };
    if parts.len() == 1 {
        return Ok(PerPhase::uniform(parse(parts[0])?));
    }
    if parts.len() != phases {
        return Err(err(
            reference,
            format!(
                "column '{column}': {} values for {phases} phases",
                parts.len()
            ),
        ));
    }
    let mut pp = PerPhase::uniform(parse(parts[0])?);
    for (i, s) in parts.iter().enumerate() {
        pp.overrides.push((i, parse(s)?));
    }
    Ok(pp)
}

fn as_rise(pp: PerPhase<f64>) -> PerPhase<DeltaT> {
    PerPhase {
        default: DeltaT(pp.default),
        overrides: pp
            .overrides
            .into_iter()
            .map(|(i, v)| (i, DeltaT(v)))
            .collect(),
    }
}

fn placement_of(reference: &str, s: &str) -> Result<Placement, String> {
    // Canonical tokens; `fixed` is accepted for PCBs/connectors whose model
    // ignores placement (FIDES 2009).
    Ok(match s.trim().to_ascii_lowercase().as_str() {
        "digital-non-interface" | "fixed" => Placement::DigitalNonInterface,
        "digital-interface" => Placement::DigitalInterface,
        "analog-low-non-interface" => Placement::AnalogueLowLevelNonInterface,
        "analog-low-interface" => Placement::AnalogueLowLevelInterface,
        "analog-power-non-interface" => Placement::AnaloguePowerNonInterface,
        "analog-power-interface" => Placement::AnaloguePowerInterface,
        other => return Err(err(reference, format!("unknown placement '{other}'"))),
    })
}

fn quality_of(row: &BomRow) -> PartQuality {
    match (row.qa_manufacturer, row.qa_component, row.epsilon) {
        (Some(qm), Some(qc), Some(e)) => PartQuality::Evaluated {
            qa_manufacturer: Grade(qm),
            qa_component: Grade(qc),
            ra_component: row.ra_component.map(Grade),
            epsilon: Epsilon(e),
        },
        // Any missing grade → Guide default Π_PM (1.7 active / 1.6 other).
        _ => PartQuality::Default,
    }
}

fn need<T: Clone>(reference: &str, what: &'static str, v: &Option<T>) -> Result<T, String> {
    v.clone()
        .ok_or_else(|| err(reference, format!("missing required column '{what}'")))
}

/// Relay/switch catalogue helpers (same code layout the golden files use).
fn contact_breaking(
    reference: &str,
    code: &str,
) -> Result<(ContactFinish, BreakingCapacity), String> {
    let n: u32 = code
        .rsplit('_')
        .next()
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| err(reference, format!("bad contact code '{code}'")))?;
    let finish = if n <= 2 {
        ContactFinish::GoldPlated
    } else {
        ContactFinish::Silver
    };
    let breaking = if n % 2 == 1 {
        BreakingCapacity::Below2A
    } else {
        BreakingCapacity::Above2A
    };
    Ok((finish, breaking))
}

fn load_protection(reference: &str, code: &str) -> Result<(LoadType, ContactProtection), String> {
    let n: u32 = code
        .rsplit('_')
        .next()
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| err(reference, format!("bad load/protection code '{code}'")))?;
    let base = if code.starts_with("ECRL") { 5 } else { 36 };
    if n < base || n >= base + 12 {
        return Err(err(
            reference,
            format!("load/protection code '{code}' out of range"),
        ));
    }
    let k = n - base;
    let load = match k / 3 {
        0 => LoadType::Capacitive,
        1 => LoadType::IncandescentLamp,
        2 => LoadType::Inductive,
        _ => LoadType::Resistive,
    };
    let prot = match k % 3 {
        0 => ContactProtection::Hermetic,
        1 => ContactProtection::NotSealed,
        _ => ContactProtection::Sealed,
    };
    Ok((load, prot))
}

fn to_component(row: &BomRow, profile: &MissionProfile) -> Result<ComponentInstance, String> {
    let n = profile.phases.len();
    let reference = row.reference.as_str();
    let sub = row.subtype.clone().unwrap_or_default();
    let app = row.appendix.clone().unwrap_or_default();
    let rise = |cell| per_phase(reference, "rise_c", cell, n, 0.0).map(as_rise);

    let family = match row.family.trim().to_ascii_uppercase().as_str() {
        "ECIC" => FamilySpec::IntegratedCircuit(IcInputs {
            case: SubtypeCode(sub),
            chip: SubtypeCode(app),
            pins: need(reference, "pins", &row.pins)?,
            junction_rise: rise(&row.rise_c)?,
        }),
        "ECAS" => FamilySpec::Asic(AsicInputs {
            case: SubtypeCode(sub),
            chip: SubtypeCode(app),
            pins: need(reference, "pins", &row.pins)?,
            junction_rise: rise(&row.rise_c)?,
            pi_process_asic: row.pi_process_asic,
        }),
        "ECDS" => FamilySpec::Discrete(DiscreteInputs {
            case: SubtypeCode(sub),
            chip: SubtypeCode(app),
            elements_in_case: row.elements.unwrap_or(1),
            junction_rise: rise(&row.rise_c)?,
            voltage_ratio: per_phase(reference, "v_ratio", &row.v_ratio, n, 0.0)?,
        }),
        "ECLE" => FamilySpec::Led(LedInputs {
            case: SubtypeCode(sub),
            chip: SubtypeCode(app),
            elements_in_case: row.elements.unwrap_or(1),
            junction_rise: rise(&row.rise_c)?,
        }),
        "ECOP" => FamilySpec::Optocoupler(OptoInputs {
            chip: SubtypeCode(sub),
            case: SubtypeCode(app),
            elements_in_case: row.elements.unwrap_or(1),
            junction_rise: rise(&row.rise_c)?,
        }),
        "ECRE" => FamilySpec::Resistor(ResistorInputs {
            subtype: SubtypeCode(sub),
            power_ratio: per_phase(reference, "p_ratio", &row.p_ratio, n, 0.0)?,
            network_size: row.network_size.unwrap_or(1),
        }),
        "ECFU" => FamilySpec::Fuse(FuseInputs {
            current_ratio: per_phase(reference, "i_ratio", &row.i_ratio, n, 0.0)?,
        }),
        "ECCC" => FamilySpec::CeramicCapacitor(CapacitorInputs {
            subtype: SubtypeCode(sub),
            voltage_ratio: per_phase(reference, "v_ratio", &row.v_ratio, n, 0.0)?,
        }),
        "ECAC" => FamilySpec::AluminiumCapacitor(CapacitorInputs {
            subtype: SubtypeCode(sub),
            voltage_ratio: per_phase(reference, "v_ratio", &row.v_ratio, n, 0.0)?,
        }),
        // Tantalum: the data row (ECTC_01..06) goes in `subtype` directly in
        // the CSV format (the gel/solid split is implied by the row).
        "ECTC" => FamilySpec::TantalumCapacitor(CapacitorInputs {
            subtype: SubtypeCode(sub),
            voltage_ratio: per_phase(reference, "v_ratio", &row.v_ratio, n, 0.0)?,
        }),
        "ECIN" => {
            // Absent rise → Guide typical value; a provided value (incl. 0)
            // overrides it (SPEC-CALC §9, interpretation 4).
            let temperature_rise = if row
                .rise_c
                .as_deref()
                .map(str::trim)
                .filter(|t| !t.is_empty())
                .is_some()
            {
                let pp = per_phase(reference, "rise_c", &row.rise_c, n, 0.0)?;
                PerPhase {
                    default: Some(DeltaT(pp.default)),
                    overrides: pp
                        .overrides
                        .into_iter()
                        .map(|(i, v)| (i, Some(DeltaT(v))))
                        .collect(),
                }
            } else {
                PerPhase::uniform(None)
            };
            FamilySpec::Magnetic(MagneticInputs {
                subtype: SubtypeCode(sub),
                temperature_rise,
            })
        }
        "ECPZ" => FamilySpec::Piezo(PiezoInputs {
            subtype: SubtypeCode(sub),
            t_max_manufacturer: Celsius(need(
                reference,
                "t_max_manufacturer_c",
                &row.t_max_manufacturer_c,
            )?),
            output_current_ratio: per_phase(reference, "i_out_ratio", &row.i_out_ratio, n, 0.0)?,
        }),
        "ECRL" => {
            let (contact, breaking) = contact_breaking(reference, &sub)?;
            let (load, protection) = load_protection(reference, &app)?;
            FamilySpec::Relay(RelayInputs {
                contact,
                breaking,
                load,
                protection,
                poles_dt: row.n_dt.unwrap_or(0),
                poles_st: row.n_st.unwrap_or(0),
                // Guide default ΔT_relay = 45 °C when the BOM is silent
                // (FIDES 2009).
                relay_rise: as_rise(per_phase(reference, "rise_c", &row.rise_c, n, 45.0)?),
                voltage_ratio: per_phase(reference, "v_ratio", &row.v_ratio, n, 0.0)?,
                current_ratio: per_phase(reference, "i_ratio", &row.i_ratio, n, 0.0)?,
                coil_voltage_ratio: per_phase(reference, "u_ratio", &row.u_ratio, n, 1.0)?,
                manoeuvres_per_hour: per_phase(
                    reference,
                    "manoeuvres_per_hour",
                    &row.manoeuvres_per_hour,
                    n,
                    0.0,
                )?,
            })
        }
        "ECSW" => {
            let (contact, breaking) = contact_breaking(reference, &sub)?;
            let (load, protection) = load_protection(reference, &app)?;
            FamilySpec::Switch(SwitchInputs {
                switch_type: SwitchType(SubtypeCode(need(
                    reference,
                    "switch_type",
                    &row.switch_type,
                )?)),
                contact,
                breaking,
                load,
                protection,
                poles_dt: row.n_dt.unwrap_or(0),
                poles_st: row.n_st.unwrap_or(0),
                voltage_ratio: per_phase(reference, "v_ratio", &row.v_ratio, n, 0.0)?,
                current_ratio: per_phase(reference, "i_ratio", &row.i_ratio, n, 0.0)?,
                manoeuvres_per_hour: per_phase(
                    reference,
                    "manoeuvres_per_hour",
                    &row.manoeuvres_per_hour,
                    n,
                    0.0,
                )?,
            })
        }
        "ECPC" => FamilySpec::Pcb(PcbInputs {
            layers: need(reference, "layers", &row.layers)?,
            connections: need(reference, "connections", &row.connections)?,
            technology: match sub.as_str() {
                "ECPC_01" => PcbTechnology::ThroughHoles,
                "ECPC_02" => PcbTechnology::BlindHoles,
                "ECPC_03" => PcbTechnology::MicroVia,
                "ECPC_04" => PcbTechnology::PadOnVia,
                other => return Err(err(reference, format!("unknown PCB technology '{other}'"))),
            },
            class: match app.as_str() {
                "ECPC_05" => PcbClass::C800,
                "ECPC_06" => PcbClass::C500,
                "ECPC_07" => PcbClass::C310,
                "ECPC_08" => PcbClass::C210,
                "ECPC_09" => PcbClass::C150,
                "ECPC_10" => PcbClass::C125,
                "ECPC_11" => PcbClass::C100,
                other => return Err(err(reference, format!("unknown PCB class '{other}'"))),
            },
        }),
        "ECCO" => FamilySpec::Connector(ConnectorInputs {
            connector_type: match sub.as_str() {
                "ECCO_01" => ConnectorType::CircularRectangular,
                "ECCO_02" => ConnectorType::Coaxial,
                "ECCO_03" => ConnectorType::PrintedCircuit,
                "ECCO_04" => ConnectorType::ComponentSupport,
                other => return Err(err(reference, format!("unknown connector type '{other}'"))),
            },
            connection: match app.as_str() {
                "ECCO_05" => ConnectionTechnology::PressFit,
                "ECCO_06" => ConnectionTechnology::SolderedThroughHole,
                "ECCO_07" => ConnectionTechnology::SolderedSmd,
                "ECCO_08" => ConnectionTechnology::WrappingBraid,
                "ECCO_09" => ConnectionTechnology::WrappingWire,
                other => return Err(err(reference, format!("unknown connection '{other}'"))),
            },
            contacts: need(reference, "contacts", &row.contacts)?,
            mating_cycles_per_year: row.mating_cycles_per_year.unwrap_or(0.0),
            insert_rise: rise(&row.rise_c)?,
        }),
        other => return Err(err(reference, format!("unknown family '{other}'"))),
    };

    Ok(ComponentInstance {
        reference: row.reference.clone(),
        quantity: row.quantity,
        placement: placement_of(reference, &row.placement)?,
        quality: quality_of(row),
        family,
    })
}

/// Diagnostic read: collect EVERY row-level problem instead of failing on
/// the first (for `fmea-forge validate`). Returns the components that did
/// parse plus one message per broken row.
pub fn validate_rows(
    path: &Path,
    profile: &MissionProfile,
) -> Result<(Vec<ComponentInstance>, Vec<String>), String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("cannot read BOM '{}': {e}", path.display()))?;
    Ok(validate_rows_str(&text, profile))
}

/// Same diagnostic read over in-memory CSV content (UI uploads).
pub fn validate_rows_str(
    csv_text: &str,
    profile: &MissionProfile,
) -> (Vec<ComponentInstance>, Vec<String>) {
    let mut reader = csv::ReaderBuilder::new()
        .trim(csv::Trim::All)
        .from_reader(csv_text.as_bytes());
    let mut components = Vec::new();
    let mut errors = Vec::new();
    for (line, row) in reader.deserialize::<BomRow>().enumerate() {
        match row {
            Err(e) => errors.push(format!("line {}: {e}", line + 2)),
            Ok(row) => match to_component(&row, profile) {
                Ok(c) => components.push(c),
                Err(e) => errors.push(format!("line {}: {e}", line + 2)),
            },
        }
    }
    (components, errors)
}

/// Read a BOM CSV into engine components (input order preserved —
/// deterministic aggregation, SPEC-CALC §7).
pub fn read_bom(path: &Path, profile: &MissionProfile) -> Result<Vec<ComponentInstance>, String> {
    let mut reader = csv::ReaderBuilder::new()
        .trim(csv::Trim::All)
        .from_path(path)
        .map_err(|e| format!("cannot read BOM '{}': {e}", path.display()))?;
    let mut out = Vec::new();
    for (line, row) in reader.deserialize::<BomRow>().enumerate() {
        let row = row.map_err(|e| format!("BOM '{}' line {}: {e}", path.display(), line + 2))?;
        out.push(to_component(&row, profile)?);
    }
    if out.is_empty() {
        return Err(format!("BOM '{}' contains no components", path.display()));
    }
    Ok(out)
}
