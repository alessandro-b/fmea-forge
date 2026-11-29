//! Typed physical quantities (brief section 2.3).
//!
//! Every public API in the engine speaks these newtypes, never bare `f64`
//! temperatures/durations, so mixing units up is a compile error. Conversions
//! are explicit functions.
//!
//! Convention on Kelvin: the FIDES 2009 Guide writes its exponentials with
//! `T + 273` (not 273.15) — e.g. Arrhenius terms `1/293 − 1/(T + 273)`
//! (FIDES 2009). We reproduce
//! that constant exactly because the reference implementation does too; the
//! machine-precision golden reproduction depends on it (SPEC-CALC section 0).

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

/// The Guide's Kelvin offset, used verbatim in every exponential (SPEC-CALC §0).
pub const GUIDE_KELVIN_OFFSET: f64 = 273.0;

macro_rules! unit {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Default)]
        #[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(transparent))]
        pub struct $name(pub f64);

        impl $name {
            /// Raw value accessor; use at formula boundaries only.
            #[inline]
            pub fn value(self) -> f64 {
                self.0
            }
        }
    };
}

unit!(
    /// Temperature in degrees Celsius.
    Celsius
);
unit!(
    /// Temperature difference / amplitude in Celsius degrees (ΔT).
    /// Distinct from [`Celsius`] so an absolute temperature can never be
    /// passed where an amplitude is expected (and vice versa).
    DeltaT
);
unit!(
    /// Duration in hours (the Guide's only time unit, section 2.2).
    Hours
);
unit!(
    /// Failure rate in FIT: 1 FIT = 10⁻⁹ failures per calendar hour
    /// (FIDES 2009).
    Fit
);
unit!(
    /// RMS random-vibration amplitude in Grms (Guide section 2.7).
    Grms
);
unit!(
    /// Relative humidity in percent, 0..=100 (Guide section 2.6).
    RelativeHumidity
);

impl Celsius {
    /// `T + 273` as used verbatim by the Guide's exponentials.
    #[inline]
    pub fn guide_kelvin(self) -> f64 {
        self.0 + GUIDE_KELVIN_OFFSET
    }

    /// Absolute temperature plus a rise, e.g. junction = ambient + rise
    /// (FIDES 2009:
    /// `T_J = T_ambient + R_JA · P_dissipated`, supplied here as a rise).
    #[inline]
    pub fn plus(self, rise: DeltaT) -> Celsius {
        Celsius(self.0 + rise.0)
    }
}

impl Fit {
    pub const ZERO: Fit = Fit(0.0);

    #[inline]
    pub fn scale(self, k: f64) -> Fit {
        Fit(self.0 * k)
    }
}

impl core::ops::Add for Fit {
    type Output = Fit;
    fn add(self, rhs: Fit) -> Fit {
        Fit(self.0 + rhs.0)
    }
}

impl core::ops::AddAssign for Fit {
    fn add_assign(&mut self, rhs: Fit) {
        self.0 += rhs.0;
    }
}
