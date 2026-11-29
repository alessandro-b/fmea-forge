//! The prediction engine: family dispatch, process scaling, aggregation.
//!
//! The [`PredictionEngine`] trait is the Phase-5 seam for additional
//! methodologies (MIL-HDBK-217F, SN 29500 — brief §3): they will implement
//! the same profile+component → prediction contract. Phase 1 ships the
//! single [`Fides2009`] implementation.

use model::component::{ComponentInstance, FamilySpec};
use model::profile::MissionProfile;
use model::units::Fit;

use crate::context::ProfileContext;
use crate::contributions::StressBreakdown;
use crate::error::EngineError;
use crate::families;
use crate::induced::pi_placement;
use crate::process::pi_pm;

/// One component's computed failure rate with its decomposition.
#[derive(Debug, Clone, PartialEq)]
pub struct Prediction {
    /// λ of ONE part (FIT).
    pub lambda_unit: Fit,
    /// λ × quantity (FIT).
    pub lambda_total: Fit,
    /// Per-stress decomposition of the UNIT λ (sums to `lambda_unit`).
    pub breakdown: StressBreakdown,
    /// Guide "limited life" warning flag (aluminium/tantalum capacitors,
    /// LEDs, relays, switches — their sheet headers carry the warning).
    pub limited_life: bool,
}

/// Whole-BOM aggregation: λ_system = Σ quantity·λ_component
/// (FIDES 2009).
#[derive(Debug, Clone, PartialEq)]
pub struct SystemPrediction {
    pub lambda_system: Fit,
    /// (reference, prediction) in input order (deterministic, SPEC-CALC §7).
    pub components: Vec<(String, Prediction)>,
}

/// A reliability-prediction methodology (Phase-5 trait, implemented for
/// FIDES 2009 only in Phase 1 — brief §3: design the trait now).
pub trait PredictionEngine {
    /// Methodology name for report stamping (e.g. "FIDES").
    fn name(&self) -> &'static str;
    /// Edition/version of the underlying standard.
    fn edition(&self) -> &'static str;
    /// Compute one component under a mission profile.
    fn predict(
        &self,
        profile: &MissionProfile,
        component: &ComponentInstance,
    ) -> Result<Prediction, EngineError>;

    /// Compute a whole BOM. Default implementation: sequential per-component
    /// prediction and left-to-right summation (bit-stable, SPEC-CALC §7).
    fn predict_system(
        &self,
        profile: &MissionProfile,
        components: &[ComponentInstance],
    ) -> Result<SystemPrediction, EngineError> {
        let mut out = Vec::with_capacity(components.len());
        let mut total = Fit::ZERO;
        for c in components {
            let p = self.predict(profile, c)?;
            total += p.lambda_total;
            out.push((c.reference.clone(), p));
        }
        Ok(SystemPrediction {
            lambda_system: total,
            components: out,
        })
    }
}

/// The FIDES 2009 Edition A engine (SPEC-CALC).
#[derive(Debug, Default, Clone, Copy)]
pub struct Fides2009;

impl Fides2009 {
    /// Compute the physical decomposition (Π_induced included) for one
    /// component — the family dispatch of SPEC-CALC §6.
    fn physical(
        &self,
        ctx: &ProfileContext,
        component: &ComponentInstance,
    ) -> Result<StressBreakdown, EngineError> {
        let reference = component.reference.as_str();
        let place = pi_placement(component.placement);
        match &component.family {
            FamilySpec::IntegratedCircuit(inputs) => {
                families::integrated_circuit::contributions(reference, ctx, place, inputs)
            }
            FamilySpec::Asic(inputs) => {
                families::asic::contributions(reference, ctx, place, inputs)
            }
            FamilySpec::Discrete(inputs) => {
                families::discrete::contributions(reference, ctx, place, inputs)
            }
            FamilySpec::Led(inputs) => families::led::contributions(reference, ctx, place, inputs),
            FamilySpec::Optocoupler(inputs) => {
                families::optocoupler::contributions(reference, ctx, place, inputs)
            }
            FamilySpec::Resistor(inputs) => {
                families::resistor::contributions(reference, ctx, place, inputs)
            }
            FamilySpec::Fuse(inputs) => {
                families::fuse::contributions(reference, ctx, place, inputs)
            }
            FamilySpec::CeramicCapacitor(inputs) => families::capacitor::contributions(
                reference,
                ctx,
                place,
                inputs,
                crate::data::capacitor::ceramic(&inputs.subtype.0),
                "ceramic capacitor",
            ),
            FamilySpec::AluminiumCapacitor(inputs) => families::capacitor::contributions(
                reference,
                ctx,
                place,
                inputs,
                crate::data::capacitor::aluminium(&inputs.subtype.0),
                "aluminium capacitor",
            ),
            FamilySpec::TantalumCapacitor(inputs) => families::capacitor::contributions(
                reference,
                ctx,
                place,
                inputs,
                crate::data::capacitor::tantalum(&inputs.subtype.0),
                "tantalum capacitor",
            ),
            FamilySpec::Magnetic(inputs) => {
                families::magnetic::contributions(reference, ctx, place, inputs)
            }
            FamilySpec::Piezo(inputs) => {
                families::piezo::contributions(reference, ctx, place, inputs)
            }
            FamilySpec::Relay(inputs) => {
                families::relay::contributions(reference, ctx, place, inputs)
            }
            FamilySpec::Switch(inputs) => {
                families::switch::contributions(reference, ctx, place, inputs)
            }
            // PCBs and connectors have a fixed Π_placement = 1
            // (FIDES 2009) — enforced by the family
            // model, not by the BOM input.
            FamilySpec::Pcb(inputs) => families::pcb::contributions(reference, ctx, inputs),
            FamilySpec::Connector(inputs) => {
                families::connector::contributions(reference, ctx, inputs)
            }
        }
    }
}

/// Families whose Guide sheet carries the "limited life" header warning.
fn limited_life(family: &FamilySpec) -> bool {
    matches!(
        family,
        FamilySpec::AluminiumCapacitor(_)
            | FamilySpec::TantalumCapacitor(_)
            | FamilySpec::Led(_)
            | FamilySpec::Relay(_)
            | FamilySpec::Switch(_)
    )
}

impl PredictionEngine for Fides2009 {
    fn name(&self) -> &'static str {
        "FIDES"
    }

    fn edition(&self) -> &'static str {
        crate::GUIDE_EDITION
    }

    fn predict(
        &self,
        profile: &MissionProfile,
        component: &ComponentInstance,
    ) -> Result<Prediction, EngineError> {
        // Profile validation + precomputation (typed errors on any domain
        // violation — brief §4.2).
        let ctx = ProfileContext::build(profile)?;
        self.predict_with_ctx(&ctx, component)
    }

    /// Whole-BOM computation building the profile context once.
    fn predict_system(
        &self,
        profile: &MissionProfile,
        components: &[ComponentInstance],
    ) -> Result<SystemPrediction, EngineError> {
        let ctx = ProfileContext::build(profile)?;
        let mut out = Vec::with_capacity(components.len());
        let mut total = Fit::ZERO;
        for c in components {
            let p = self.predict_with_ctx(&ctx, c)?;
            total += p.lambda_total;
            out.push((c.reference.clone(), p));
        }
        Ok(SystemPrediction {
            lambda_system: total,
            components: out,
        })
    }
}

impl Fides2009 {
    /// Component computation against a pre-built context.
    pub fn predict_with_ctx(
        &self,
        ctx: &ProfileContext,
        component: &ComponentInstance,
    ) -> Result<Prediction, EngineError> {
        if component.quantity == 0 {
            return Err(EngineError::BadComponentCount {
                reference: component.reference.clone(),
                what: "quantity",
                value: component.quantity,
            });
        }
        let physical = self.physical(ctx, component)?;
        // λ = λ_Physical · Π_PM · Π_Process — the process factors multiply
        // the whole physical term (FIDES 2009),
        // so the per-stress decomposition scales uniformly.
        let pm = pi_pm(&component.reference, &component.family, &component.quality)?;
        let breakdown = physical.scale(pm * ctx.pi_process);
        let lambda_unit = breakdown.total();
        Ok(Prediction {
            lambda_unit,
            lambda_total: lambda_unit.scale(f64::from(component.quantity)),
            breakdown,
            limited_life: limited_life(&component.family),
        })
    }
}
