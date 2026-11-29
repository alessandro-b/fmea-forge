//! Component (BOM item) description — the engine-facing input vocabulary.
//!
//! A component is a family-specific set of technological inputs plus the
//! process-quality grades feeding Π_PM and the placement feeding Π_induced.
//! Per-phase application inputs (voltage/power/current ratios, temperature
//! rises) are modelled as [`PerPhase`] values: a default plus optional
//! per-phase overrides, resolved against the profile's phase count by the
//! engine. Subtype selection uses the Guide/reference subtype codes
//! (e.g. `ECRE_06`) validated by the engine's data tables — unknown codes
//! yield a typed error, never a guess.

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::units::{Celsius, DeltaT};

/// A per-phase input: one default value and optional (phase-index, value)
/// overrides. `resolve(n)` expands to one value per phase.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct PerPhase<T: Copy> {
    pub default: T,
    /// Overrides as (0-based phase index, value).
    pub overrides: Vec<(usize, T)>,
}

impl<T: Copy> PerPhase<T> {
    pub fn uniform(value: T) -> Self {
        PerPhase {
            default: value,
            overrides: Vec::new(),
        }
    }

    /// Expand to `n` per-phase values. Returns `Err(index)` when an override
    /// references a phase that does not exist.
    pub fn resolve(&self, n: usize) -> Result<Vec<T>, usize> {
        let mut out = vec![self.default; n];
        for &(i, v) in &self.overrides {
            if i >= n {
                return Err(i);
            }
            out[i] = v;
        }
        Ok(out)
    }
}

/// Π_placement class (FIDES 2009).
/// PCBs and connectors ignore this (their placement is fixed at 1.0 per
/// FIDES 2009).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum Placement {
    DigitalNonInterface,
    DigitalInterface,
    AnalogueLowLevelNonInterface,
    AnalogueLowLevelInterface,
    AnaloguePowerNonInterface,
    AnaloguePowerInterface,
}

/// 0..=3 quality-assurance grade (QA_manufacturer, QA_component,
/// RA_component — FIDES 2009).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Grade(pub u8);

/// Buyer-experience factor ε, 1..=4 (FIDES 2009).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Epsilon(pub u8);

/// Part-manufacturing quality inputs feeding Π_PM (SPEC-CALC section 3.1).
/// `Default` uses the Guide fallback values 1.7 (active) / 1.6 (other) when
/// the component quality was not evaluated (FIDES 2009).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum PartQuality {
    /// Π_PM computed from the grades (active parts also use RA_component).
    Evaluated {
        qa_manufacturer: Grade,
        qa_component: Grade,
        /// Required for active parts (IC/ASIC/discrete/LED/optocoupler),
        /// ignored for others.
        ra_component: Option<Grade>,
        epsilon: Epsilon,
    },
    /// Not evaluated: Guide default value.
    Default,
}

// ------------------------------------------------------------------ families

/// Subtype code as printed in the Guide/reference catalogues, e.g. "ECRE_06".
/// Validated against the engine's data tables (unknown code = typed error).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(transparent))]
pub struct SubtypeCode(pub String);

/// Integrated circuits (FIDES 2009).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct IcInputs {
    /// Case subtype code (ECIC_01..ECIC_56 per-Np-range rows).
    pub case: SubtypeCode,
    /// Chip type code (ECIC_57..ECIC_63, λ_0TH table FIDES 2009).
    pub chip: SubtypeCode,
    /// Np — number of pins (QFN rows: case area in mm²), FIDES 2009.
    pub pins: u32,
    /// Junction temperature rise over ambient per phase (T_J = T_amb + rise).
    pub junction_rise: PerPhase<DeltaT>,
}

/// ASIC (FIDES 2009): the IC physical model plus
/// Π_Process_ASIC and its own chip table (ECAS_01..05).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct AsicInputs {
    pub case: SubtypeCode,
    pub chip: SubtypeCode,
    pub pins: u32,
    pub junction_rise: PerPhase<DeltaT>,
    /// Π_Process_ASIC value; `None` = Guide default 2.5 (FIDES 2009).
    pub pi_process_asic: Option<f64>,
}

/// Discrete semiconductors (FIDES 2009).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct DiscreteInputs {
    /// Case group code (ECDS_01..ECDS_09, FIDES 2009).
    pub case: SubtypeCode,
    /// Chip type code (ECDS_10..ECDS_23, FIDES 2009 — the reference implementation code order).
    pub chip: SubtypeCode,
    /// N — elements sharing one case (λ_0TH × √N rule, FIDES 2009).
    pub elements_in_case: u32,
    pub junction_rise: PerPhase<DeltaT>,
    /// V_applied/V_rated per phase — used by Π_El for signal diodes only
    /// (FIDES 2009); ignored for other chip types.
    pub voltage_ratio: PerPhase<f64>,
}

/// LED (FIDES 2009).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct LedInputs {
    /// Case code (ECLE_01..ECLE_15, FIDES 2009).
    pub case: SubtypeCode,
    /// Chip: colour/white (ECLE_16/ECLE_17, FIDES 2009).
    pub chip: SubtypeCode,
    pub elements_in_case: u32,
    pub junction_rise: PerPhase<DeltaT>,
}

/// Optocouplers (FIDES 2009).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct OptoInputs {
    /// Chip type (ECOP_01 photodiode / ECOP_02 phototransistor, FIDES 2009).
    pub chip: SubtypeCode,
    /// Case code: ECOP_03..ECOP_11 (discrete cases) or an IC case is also
    /// allowed by the Guide — here we accept ECOP_* case codes only, mapped
    /// to the discrete case table (FIDES 2009 note).
    pub case: SubtypeCode,
    pub elements_in_case: u32,
    pub junction_rise: PerPhase<DeltaT>,
}

/// Resistors (FIDES 2009).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct ResistorInputs {
    /// Subtype code (ECRE_01..ECRE_13, FIDES 2009).
    pub subtype: SubtypeCode,
    /// P_applied/P_rated per phase (thermo-electrical factor, FIDES 2009).
    pub power_ratio: PerPhase<f64>,
    /// N_R — resistors in an SMD network (λ_0 = 0.01·√N_R, FIDES 2009);
    /// meaningful for ECRE_07 only, defaulted to 1 elsewhere.
    pub network_size: u32,
}

/// Fuses (FIDES 2009).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct FuseInputs {
    /// I_applied/I_rated per phase (FIDES 2009).
    pub current_ratio: PerPhase<f64>,
}

/// Ceramic / aluminium / tantalum capacitors share the same input shape
/// (FIDES 2009): a subtype row plus the voltage ratio.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct CapacitorInputs {
    pub subtype: SubtypeCode,
    /// V_applied/V_rated per phase.
    pub voltage_ratio: PerPhase<f64>,
}

/// Magnetics (FIDES 2009).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct MagneticInputs {
    /// Subtype code (ECIN_01..ECIN_05, FIDES 2009).
    pub subtype: SubtypeCode,
    /// Component temperature rise ΔT per phase. `None` default = use the
    /// Guide's typical value from the subtype table; a BOM-provided value
    /// overrides it (SPEC-CALC section 9, interpretation 4).
    pub temperature_rise: PerPhase<Option<DeltaT>>,
}

/// Piezoelectric components (FIDES 2009).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct PiezoInputs {
    /// Subtype code (ECPZ_01..ECPZ_04, FIDES 2009).
    pub subtype: SubtypeCode,
    /// T_ambient-max specified by the manufacturer (Π_rating_TH, FIDES 2009).
    pub t_max_manufacturer: Celsius,
    /// I_output/I_max-output per phase — oscillators only (Π_rating_EL).
    pub output_current_ratio: PerPhase<f64>,
}

/// Contact finish + breaking capacity for relays/switches
/// (FIDES 2009 tables).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum ContactFinish {
    GoldPlated,
    Silver,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum BreakingCapacity {
    /// < 2 A
    Below2A,
    /// > 2 A
    Above2A,
}

/// Load type driving π_load, S_V and S_I (FIDES 2009).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum LoadType {
    Resistive,
    Inductive,
    IncandescentLamp,
    Capacitive,
}

/// Relay/switch protection level driving π_prot_CHI / π_prot_TCY.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum ContactProtection {
    Hermetic,
    Sealed,
    NotSealed,
}

/// Monostable electromechanical relays (FIDES 2009).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct RelayInputs {
    pub contact: ContactFinish,
    pub breaking: BreakingCapacity,
    pub load: LoadType,
    pub protection: ContactProtection,
    /// N_DT / N_ST poles (π_pole = 1.25·N_DT + 0.5·N_ST + 0.5, FIDES 2009).
    pub poles_dt: u32,
    pub poles_st: u32,
    /// ΔT_relay per phase; Guide default 45 °C for a continuously activated
    /// relay (FIDES 2009).
    pub relay_rise: PerPhase<DeltaT>,
    /// V_contact/V_nominal per phase.
    pub voltage_ratio: PerPhase<f64>,
    /// I_contact/I_nominal per phase.
    pub current_ratio: PerPhase<f64>,
    /// U_nominal/U_coil (electrical factor term, FIDES 2009).
    pub coil_voltage_ratio: PerPhase<f64>,
    /// Manoeuvres per hour per phase (π_manoeuvres, FIDES 2009).
    pub manoeuvres_per_hour: PerPhase<f64>,
}

/// Manual-action / limit switch type driving the C coefficients
/// (FIDES 2009).
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct SwitchType(pub SubtypeCode); // ECSW_48..ECSW_56

/// Switches (FIDES 2009).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct SwitchInputs {
    pub switch_type: SwitchType,
    pub contact: ContactFinish,
    pub breaking: BreakingCapacity,
    pub load: LoadType,
    pub protection: ContactProtection,
    pub poles_dt: u32,
    pub poles_st: u32,
    pub voltage_ratio: PerPhase<f64>,
    pub current_ratio: PerPhase<f64>,
    pub manoeuvres_per_hour: PerPhase<f64>,
}

/// PCB technology (Π_Techno-PCB, FIDES 2009).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum PcbTechnology {
    ThroughHoles,
    BlindHoles,
    MicroVia,
    PadOnVia,
}

/// PCB track class — minimum conductor width/spacing in µm (Π_Class, FIDES 2009).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum PcbClass {
    C800,
    C500,
    C310,
    C210,
    C150,
    C125,
    C100,
}

/// Printed circuit board (FIDES 2009).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct PcbInputs {
    pub layers: u32,
    /// N_connection — SMD + through-hole connection points (FIDES 2009).
    pub connections: u32,
    pub technology: PcbTechnology,
    pub class: PcbClass,
}

/// Connector type (λ_type, FIDES 2009).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum ConnectorType {
    CircularRectangular,
    Coaxial,
    PrintedCircuit,
    ComponentSupport,
}

/// Connection technology (Π_connection, FIDES 2009).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum ConnectionTechnology {
    PressFit,
    SolderedThroughHole,
    SolderedSmd,
    WrappingBraid,
    WrappingWire,
}

/// Connectors (FIDES 2009). Half-connector-pair model.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct ConnectorInputs {
    pub connector_type: ConnectorType,
    pub connection: ConnectionTechnology,
    /// N_contact (Π_contact = √N, FIDES 2009).
    pub contacts: u32,
    /// N_annual-cycles: mating/unmating cycles per year (Π_cycle, FIDES 2009).
    pub mating_cycles_per_year: f64,
    /// ΔT_insert per phase (either measured or a·I^1.85 from the gauge
    /// table, resolved upstream — the engine takes the rise directly).
    pub insert_rise: PerPhase<DeltaT>,
}

/// The family-specific technological description of a component.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum FamilySpec {
    IntegratedCircuit(IcInputs),
    Asic(AsicInputs),
    Discrete(DiscreteInputs),
    Led(LedInputs),
    Optocoupler(OptoInputs),
    Resistor(ResistorInputs),
    Fuse(FuseInputs),
    CeramicCapacitor(CapacitorInputs),
    AluminiumCapacitor(CapacitorInputs),
    TantalumCapacitor(CapacitorInputs),
    Magnetic(MagneticInputs),
    Piezo(PiezoInputs),
    Relay(RelayInputs),
    Switch(SwitchInputs),
    Pcb(PcbInputs),
    Connector(ConnectorInputs),
}

impl FamilySpec {
    /// Active parts use the /36 Part_Grade form with RA_component
    /// (FIDES 2009: "active parts
    /// (integrated circuits, discrete semiconductors, LED, optocouplers)"
    /// — ASICs inherit the IC treatment, FIDES 2009).
    pub fn is_active_part(&self) -> bool {
        matches!(
            self,
            FamilySpec::IntegratedCircuit(_)
                | FamilySpec::Asic(_)
                | FamilySpec::Discrete(_)
                | FamilySpec::Led(_)
                | FamilySpec::Optocoupler(_)
        )
    }
}

/// One BOM line: a component with its quantity and quality/placement data.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct ComponentInstance {
    /// Designator/reference (e.g. "C1"); free text, reporting only.
    pub reference: String,
    pub quantity: u32,
    pub placement: Placement,
    pub quality: PartQuality,
    pub family: FamilySpec,
}
