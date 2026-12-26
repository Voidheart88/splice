//! Precomputed companion-model coefficients for transient integration.
//!
//! Every reactive element (capacitor, inductor, coupled inductors, integrator)
//! needs the same small set of per-timestep coefficients derived from the
//! chosen integration method. [`CompanionCoeffs`] computes them once per
//! timestep (cold path) and hands plain data to the element evaluation, so the
//! hot loop stays branch-free arithmetic with no dynamic dispatch.
//!
//! The coefficients encode the BDF formula
//! `a0·x[n] + a1·x[n-1] + … + ak·x[n-k] = Δt·f(x[n])`
//! plus the extra state term used by the trapezoidal rule.

use crate::sim::options::IntegrationMethodEnum;
use crate::spot::{DEFAULT_CONDUCTANCE, Numeric};
use num::{One, Zero};

/// Maximum BDF order supported by [`CompanionCoeffs`].
pub const COMPANION_MAX_ORDER: usize = 6;

const BACKWARD_EULER: [Numeric; 2] = [1.0, -1.0];
const TRAPEZOIDAL: [Numeric; 2] = [2.0, -2.0];
const BDF2: [Numeric; 3] = [1.5, -2.0, 0.5];
const BDF3: [Numeric; 4] = [11.0 / 6.0, -3.0, 1.5, -1.0 / 3.0];
const BDF4: [Numeric; 5] = [25.0 / 12.0, -4.0, 3.0, -4.0 / 3.0, 0.25];
const BDF5: [Numeric; 6] = [137.0 / 60.0, -5.0, 5.0, -10.0 / 3.0, 1.25, -0.2];
const BDF6: [Numeric; 7] = [147.0 / 60.0, -6.0, 7.5, -20.0 / 3.0, 3.75, -1.2, 1.0 / 6.0];

/// Returns the BDF coefficients for a Gear order, falling back to first order
/// for unsupported orders (matching the previous `unwrap_or(First)` behaviour).
const fn bdf_coefficients(order: usize) -> &'static [Numeric] {
    match order {
        2 => &BDF2,
        3 => &BDF3,
        4 => &BDF4,
        5 => &BDF5,
        6 => &BDF6,
        _ => &BACKWARD_EULER,
    }
}

/// Warns once per process when an out-of-range Gear order silently uses
/// first-order coefficients (the companion is built per timestep, so an
/// ungated warning would repeat for every step).
static BDF_FALLBACK_WARN: std::sync::Once = std::sync::Once::new();

/// Emits the once-per-process fallback warning for `order`.
fn warn_bdf_fallback(order: usize) {
    BDF_FALLBACK_WARN.call_once(|| {
        log::warn!(
            "Gear/BDF order {order} is unsupported (1-6) - falling back to Backward Euler coefficients"
        );
    });
}

/// Returns `(coefficients, capacitor current weight, inductor voltage weight)`.
///
/// The weights activate the extra state terms of the trapezoidal rule:
/// the previous capacitor current and the previous inductor voltage.
fn method_coefficients(method: &IntegrationMethodEnum) -> (&'static [Numeric], Numeric, Numeric) {
    match method {
        IntegrationMethodEnum::BackwardEuler => (&BACKWARD_EULER, Numeric::zero(), Numeric::zero()),
        IntegrationMethodEnum::Trapezoidal => (&TRAPEZOIDAL, 1.0, 1.0),
        IntegrationMethodEnum::GearBdf { order } => {
            // Orders 1-6 are exact BDF coefficients (order 1 is Backward
            // Euler); anything else silently falls back - say so once.
            if !(1..=6).contains(order) {
                warn_bdf_fallback(*order);
            }
            (bdf_coefficients(*order), Numeric::zero(), Numeric::zero())
        }
    }
}

/// Precomputed companion-model coefficients for one transient timestep.
///
/// Instances are produced once per timestep and shared by every reactive
/// element. All scales are precomputed, so element evaluation performs only
/// multiplications and additions.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CompanionCoeffs {
    /// Leading BDF coefficient `a0`.
    a0: Numeric,
    /// Trailing BDF coefficients `a1..ak`.
    tail: [Numeric; COMPANION_MAX_ORDER],
    /// Number of valid trailing coefficients.
    len: usize,
    /// Timestep `Δt`.
    dt: Numeric,
    /// `a0 / Δt` - multiplies capacitance for the equivalent conductance.
    cap_g_scale: Numeric,
    /// `Δt / a0` - multiplies inverse inductance for the equivalent conductance.
    /// At the DC operating point it is the short-circuit conductance itself.
    ind_g_scale: Numeric,
    /// `-a_i / Δt` - multiplies capacitor voltage history.
    voltage_scale: [Numeric; COMPANION_MAX_ORDER],
    /// `-a_i / a0` - multiplies inductor current history.
    current_scale: [Numeric; COMPANION_MAX_ORDER],
    /// Weight of the previous capacitor current (trapezoidal only).
    cap_i_weight: Numeric,
    /// Weight of the previous inductor voltage (trapezoidal only).
    ind_v_weight: Numeric,
    /// Whether these are DC operating-point coefficients.
    dc: bool,
}

impl CompanionCoeffs {
    /// Coefficients for a DC operating point: capacitors are open,
    /// inductors are shorts, no history terms.
    pub fn dc() -> Self {
        Self {
            a0: Numeric::one(),
            tail: [Numeric::zero(); COMPANION_MAX_ORDER],
            len: 0,
            dt: Numeric::one(),
            cap_g_scale: Numeric::zero(),
            ind_g_scale: DEFAULT_CONDUCTANCE,
            voltage_scale: [Numeric::zero(); COMPANION_MAX_ORDER],
            current_scale: [Numeric::zero(); COMPANION_MAX_ORDER],
            cap_i_weight: Numeric::zero(),
            ind_v_weight: Numeric::zero(),
            dc: true,
        }
    }

    /// Returns `true` for DC operating-point coefficients.
    #[must_use]
    pub const fn is_dc(&self) -> bool {
        self.dc
    }

    /// Builds the coefficients for an integration method and timestep.
    pub fn for_method(method: &IntegrationMethodEnum, dt: Numeric) -> Self {
        let (coefficients, cap_i_weight, ind_v_weight) = method_coefficients(method);
        Self::from_coefficients(coefficients, dt, cap_i_weight, ind_v_weight)
    }

    /// Builds the coefficients from the BDF coefficient slice.
    fn from_coefficients(
        coefficients: &[Numeric],
        dt: Numeric,
        cap_i_weight: Numeric,
        ind_v_weight: Numeric,
    ) -> Self {
        let a0 = coefficients.first().copied().unwrap_or_else(Numeric::one);
        let mut tail = [Numeric::zero(); COMPANION_MAX_ORDER];
        tail.iter_mut()
            .zip(coefficients.iter().skip(1))
            .for_each(|(slot, &coefficient)| *slot = coefficient);
        Self {
            a0,
            tail,
            len: coefficients
                .len()
                .saturating_sub(1)
                .min(COMPANION_MAX_ORDER),
            dt,
            cap_g_scale: a0 / dt,
            ind_g_scale: dt / a0,
            voltage_scale: tail.map(|coefficient| -coefficient / dt),
            current_scale: tail.map(|coefficient| -coefficient / a0),
            cap_i_weight,
            ind_v_weight,
            dc: false,
        }
    }

    /// Returns the timestep `Δt`.
    #[must_use]
    pub const fn dt(&self) -> Numeric {
        self.dt
    }

    /// Returns the leading BDF coefficient `a0`.
    #[must_use]
    pub const fn a0(&self) -> Numeric {
        self.a0
    }

    /// Equivalent conductance of a capacitor: `a0·C/Δt`.
    #[must_use]
    pub fn capacitor_conductance(&self, capacitance: Numeric) -> Numeric {
        self.cap_g_scale * capacitance
    }

    /// Equivalent conductance of an inductor: `Δt/(a0·L)`.
    ///
    /// At the DC operating point an inductor is a short with the fixed
    /// [`DEFAULT_CONDUCTANCE`] independent of `L` - scaling it with `1/L`
    /// produces stamps so large that they cancel exactly in the LU
    /// factorization, making the matrix numerically singular.
    #[must_use]
    pub fn inductor_conductance(&self, inductance: Numeric) -> Numeric {
        if self.dc {
            return self.ind_g_scale;
        }
        self.ind_g_scale / inductance
    }

    /// History current source of a capacitor:
    /// `-(C/Δt)·Σ a_i·v[n-i] + cap_i_weight·i[n-1]`.
    #[must_use]
    pub fn capacitor_history_current(
        &self,
        capacitance: Numeric,
        voltage_history: &[Numeric],
        previous_current: Numeric,
    ) -> Numeric {
        let voltage_term: Numeric = self
            .voltage_scale
            .iter()
            .take(self.len)
            .zip(voltage_history)
            .map(|(scale, voltage)| scale * voltage)
            .sum();
        self.cap_i_weight
            .mul_add(previous_current, capacitance * voltage_term)
    }

    /// History current source of an inductor:
    /// `-(1/a0)·Σ a_i·i[n-i] + ind_v_weight·g·v[n-1]`.
    #[must_use]
    pub fn inductor_history_current(
        &self,
        inductance: Numeric,
        current_history: &[Numeric],
        previous_voltage: Numeric,
    ) -> Numeric {
        self.ind_v_weight.mul_add(
            self.inductor_conductance(inductance) * previous_voltage,
            self.bdf_history_current(current_history),
        )
    }

    /// Weighted BDF history sum: `-(1/a0)·Σ a_i·x[n-i]`.
    #[must_use]
    pub fn bdf_history_current(&self, history: &[Numeric]) -> Numeric {
        self.current_scale
            .iter()
            .take(self.len)
            .zip(history)
            .map(|(scale, value)| scale * value)
            .sum()
    }

    /// Returns `1` for the trapezoidal rule and `0` otherwise.
    #[must_use]
    pub const fn trapezoidal_weight(&self) -> Numeric {
        self.ind_v_weight
    }

    /// Capacitor current at the current solution: `g·v[n] - i_hist`.
    #[must_use]
    pub fn capacitor_current(
        &self,
        capacitance: Numeric,
        voltage: Numeric,
        voltage_history: &[Numeric],
        previous_current: Numeric,
    ) -> Numeric {
        let history =
            self.capacitor_history_current(capacitance, voltage_history, previous_current);
        self.capacitor_conductance(capacitance)
            .mul_add(voltage, -history)
    }

    /// Inductor current at the current solution: `g·v[n] + i_hist`.
    #[must_use]
    pub fn inductor_current(
        &self,
        inductance: Numeric,
        voltage: Numeric,
        current_history: &[Numeric],
        previous_voltage: Numeric,
    ) -> Numeric {
        let history = self.inductor_history_current(inductance, current_history, previous_voltage);
        self.inductor_conductance(inductance)
            .mul_add(voltage, history)
    }
}
