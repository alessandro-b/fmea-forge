//! Connector base-rate factors (FIDES 2009,
//! VERIFIED; matched against the reference dataset and goldens CN1..CN3).

use model::component::{ConnectionTechnology, ConnectorType};

/// C_sensitivity for connectors (FIDES 2009).
pub const CONNECTOR_C_SENSITIVITY: f64 = 4.4;

/// λ_type (FIDES 2009).
pub fn lambda_type(t: ConnectorType) -> f64 {
    match t {
        ConnectorType::CircularRectangular => 0.05,
        ConnectorType::Coaxial => 0.07,
        ConnectorType::PrintedCircuit => 0.1,
        ConnectorType::ComponentSupport => 0.1,
    }
}

/// Π_connection (the sheet's "Π_report", FIDES 2009).
pub fn pi_connection(c: ConnectionTechnology) -> f64 {
    match c {
        ConnectionTechnology::PressFit => 1.0,
        ConnectionTechnology::SolderedThroughHole => 6.0,
        ConnectionTechnology::SolderedSmd => 10.0,
        ConnectionTechnology::WrappingBraid => 3.0,
        ConnectionTechnology::WrappingWire => 2.0,
    }
}

/// Π_cycle = 0.2 · N^0.25, floored at 0.2 for less than one mating cycle a
/// year (FIDES 2009).
#[inline]
pub fn pi_cycle(mating_cycles_per_year: f64) -> f64 {
    if mating_cycles_per_year < 1.0 {
        0.2
    } else {
        0.2 * mating_cycles_per_year.powf(0.25)
    }
}

/// ΔT_insert gauge constants: (gauge, a) with ΔT = a · I^1.85 (FIDES 2009).
/// Offered as a helper for BOM preprocessing; the engine consumes the
/// resolved per-phase rise directly.
pub const INSERT_GAUGE_A: &[(u32, f64)] = &[
    (32, 3.256),
    (30, 2.856),
    (28, 2.286),
    (24, 1.345),
    (22, 0.989),
    (20, 0.64),
    (18, 0.429),
    (16, 0.274),
    (12, 0.1),
];
