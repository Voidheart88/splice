use num::Complex;

pub type Numeric = f64;
pub type ComplexNumeric = Complex<Numeric>;

/// Zero
pub const NUMERIC_ZERO: Numeric = 0.0;

/// One
pub const NUMERIC_ONE: Numeric = 1.0;

/// Two
pub const NUMERIC_TWO: Numeric = 2.0;

/// Ten
pub const NUMERIC_TEN: Numeric = 10.0;

/// Pi
pub const NUMERIC_PI: Numeric = std::f64::consts::PI;

/// Autotune timestep divisor (fraction of smallest time constant)
#[doc(hidden)]
pub const AUTOTUNE_TIMESTEP_DIVISOR: Numeric = 20.0;

/// Autotune wide frequency ratio threshold for decade sweep
#[doc(hidden)]
pub const AUTOTUNE_WIDE_FREQ_RATIO: Numeric = 100.0;

/// Minimum junction voltage threshold for BJT Ebers-Moll overflow guard
#[doc(hidden)]
pub const BJT_MIN_JUNCTION_VOLTAGE: Numeric = -100.0;

/// Exponent clamp keeping junction exponentials finite.
///
/// exp(40) ≈ 2.4e17 stays finite in f64, so currents and conductances never overflow.
#[doc(hidden)]
pub const MAX_JUNCTION_EXPONENT: Numeric = 40.0;

/// Boltzmann constant J/K
pub const KB: Numeric = 1.380_649e-23;

/// Elementary Charge
pub const ELE_CHRG: Numeric = 1.602_176_634e-19;

/// Oxide permittivity F/m: SiO2 relative permittivity (3.9) times the
/// vacuum permittivity.
pub const EPS_OX: Numeric = 3.9 * 8.854_187_812_8e-12;

/// Silicon permittivity F/m: Si relative permittivity (11.7) times the
/// vacuum permittivity.
pub const EPS_SI: Numeric = 11.7 * 8.854_187_812_8e-12;

/// Room temperature in K (SPICE default, 27 °C)
pub const TEMP: Numeric = 300.15;

/// Nominal temperature in K (27 °C, SPICE default for model parameters)
pub const TEMP_NOMINAL: Numeric = 300.15;

/// Offset between Celsius and Kelvin (0 °C = 273.15 K)
pub const CELSIUS_OFFSET: Numeric = 273.15;

/// Silicon bandgap at 0 K in eV: `Eg(T) = SILICON_BANDGAP_ZERO
/// − SILICON_BANDGAP_ALPHA·T²/(T + SILICON_BANDGAP_BETA)` (ngspice `diotemp.c`)
pub const SILICON_BANDGAP_ZERO: Numeric = 1.16;

/// Silicon bandgap temperature coefficient in eV/K
pub const SILICON_BANDGAP_ALPHA: Numeric = 7.02e-4;

/// Silicon bandgap temperature offset in K
pub const SILICON_BANDGAP_BETA: Numeric = 1108.0;

/// SPICE bandgap reference factor of the junction temperature equations
pub const JUNCTION_REF_FACTOR: Numeric = 1.115_087_7;

/// SPICE junction temperature coefficient in 1/K
pub const JUNCTION_TEMP_COEFF: Numeric = 400e-6;

/// Guard epsilon for divisions and solver drop tolerances
#[doc(hidden)]
pub const NUMERIC_EPSILON: Numeric = 1e-12;

/// The default conductance for inductors in S
///
/// At the DC operating point an inductor is a short. The value is large
/// enough to be negligible against circuit conductances, but bounded: bigger
/// stamps (e.g. `1/L`-scaled infinities) cancel exactly in the LU
/// factorization and make the matrix numerically singular.
#[doc(hidden)]
pub const DEFAULT_CONDUCTANCE: Numeric = 1e8;

/// The default temperature voltage.
///
/// Test convenience: the production stamping paths take `vt` as a parameter
/// (the simulator derives it from the configured temperature), so `UT` has
/// no production user and exists only for the test builds that pin stamp
/// values at a fixed thermal voltage.
#[cfg(test)]
pub const UT: Numeric = KB * TEMP / ELE_CHRG;

#[doc(hidden)]
pub const DIO_GUESS: Numeric = 0.4;

/// Define tolerance and maximum number of iterations
#[doc(hidden)]
pub const VECTOL: Numeric = 1e-6;
#[doc(hidden)]
pub const MAXITER: usize = 1000;

/// Default relative tolerance for Newton convergence (SPICE `RELTOL`).
///
/// The step test is `|Δx| <= reltol*max(|old|,|new|) + abstol`; the relative
/// term keeps small node voltages from being dominated by the absolute one.
pub const DEFAULT_RELTOL: Numeric = 1e-3;

/// Default absolute tolerance for Newton convergence.
///
/// Also the residual (KCL) bound: an absolute current tolerance that is too
/// loose lets high-impedance nodes settle far from the solution.
pub const DEFAULT_ABSTOL: Numeric = VECTOL;

/// Default maximum number of Newton iterations.
pub const DEFAULT_MAXITER: usize = MAXITER;

/// Constants for adaptive timestep control
#[doc(hidden)]
pub const ADAPTIVE_MIN_TIMESTEP: Numeric = 1e-9;
#[doc(hidden)]
pub const ADAPTIVE_MAX_TIMESTEP: Numeric = 1e-3;
#[doc(hidden)]
pub const ADAPTIVE_INITIAL_TIMESTEP: Numeric = 1e-6;
#[doc(hidden)]
pub const ADAPTIVE_TOLERANCE: Numeric = 1e-4;
#[doc(hidden)]
pub const ADAPTIVE_SAFETY_FACTOR: Numeric = 0.9;
#[doc(hidden)]
pub const ADAPTIVE_MAX_GROWTH_FACTOR: Numeric = 2.0;
#[doc(hidden)]
pub const ADAPTIVE_MIN_GROWTH_FACTOR: Numeric = 0.5;

/// Starting shunt conductance of the gmin-stepping fallback.
#[doc(hidden)]
pub const GMIN_STEP_START: Numeric = 1e-3;

/// Factor by which gmin stepping lowers the shunt conductance per step.
#[doc(hidden)]
pub const GMIN_STEP_FACTOR: Numeric = 10.0;

/// Maximum Newton solves of the gmin-stepping fallback.
#[doc(hidden)]
pub const GMIN_STEP_BUDGET: usize = 30;

/// Timestep halvings allowed when a transient Newton solve fails.
#[doc(hidden)]
pub const TRAN_STEP_RETRIES: usize = 5;

/// Factor a failed transient step is shrunk by before retrying.
#[doc(hidden)]
pub const TRAN_STEP_SHRINK: Numeric = 0.5;

/// Pivot-magnitude threshold below which a column counts as singular.
///
/// Compared against the partial-pivot magnitude; a column whose largest
/// entry falls below this value makes the matrix numerically non-invertible.
#[doc(hidden)]
pub const PIVOT_MAGNITUDE_FLOOR: Numeric = 1e-300;

/// Sum of relative changes between two vectors.
///
/// Each term is `|new - old| / max(|old|, |new|, epsilon)`, guarding against
/// division by zero. Used for timestep error estimation.
pub fn relative_change_sum(old: &[Numeric], new: &[Numeric]) -> Numeric {
    old.iter()
        .zip(new.iter())
        .map(|(&old, &new)| {
            let denominator = old.abs().max(new.abs()).max(NUMERIC_EPSILON);
            (new - old).abs() / denominator
        })
        .sum()
}
