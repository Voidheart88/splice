/// The Diode Module. As every module this module encapsulates everything regarding a diode bundle
/// This includes parsing from various formats as well as the conductance-behaviour.
pub(crate) mod serde;
pub(crate) mod spice;

use std::sync::Arc;

use num::traits::FloatConst;
use num::{One, Zero};

use super::*;
use crate::frontends::spice::ModelParams;
use crate::models::terminal_utils::match_two_terminal;
use crate::spot::*;

/// Small-signal AC parameters for diode
#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub struct DiodeACParams {
    pub g: Numeric, // Small-signal conductance
    pub c: Numeric, // Junction + diffusion capacitance
}

/// A structure representing a Diode with all their options.
#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub struct DiodeBundle {
    name: Arc<str>,
    anode: Option<Variable>,
    cathode: Option<Variable>,
    value: DiodeOptions,
    ac_mode: Option<DiodeACParams>, // Small-signal AC parameters (None = nonlinear mode)
    model_name: Option<Arc<str>>,
}

/// An struct representing possible Diode options.
#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub struct DiodeOptions {
    pub is: Numeric,
    pub n: Numeric,
    pub rs: Option<Numeric>,
    pub bv: Option<Numeric>,  // Reverse breakdown voltage
    pub ibv: Option<Numeric>, // Current at breakdown voltage
    // Junction capacitance parameters
    pub cjo: Numeric, // Zero-bias junction capacitance (default 1pF)
    pub vj: Numeric,  // Junction potential (built-in voltage) (default 0.8V)
    pub m: Numeric,   // Grading coefficient (default 0.5 = abrupt junction)
    pub tt: Numeric,  // Transit time (default 1e-7 s = small transit time)
    // Temperature parameters
    pub eg: Numeric,   // Bandgap voltage (default 1.11 eV for Si)
    pub xti: Numeric,  // IS temperature exponent (default 3.0)
    pub tnom: Numeric, // Nominal temperature in K (SPICE default 27 C, model reference)
    // High-injection parameters
    pub ikf: Option<Numeric>, // High-injection knee current (A)
    // Recombination current parameters
    pub isr: Option<Numeric>, // Recombination saturation current (A)
    pub nr: Numeric,          // Recombination emission coefficient (default 2.0)
    // Noise parameters (parsed but noise analysis not yet implemented)
    // WARNING: These parameters are stored for future noise analysis support
    pub kf: Option<Numeric>, // Flicker noise coefficient
    pub af: Option<Numeric>, // Flicker noise exponent
}

impl Default for DiodeOptions {
    fn default() -> Self {
        Self {
            is: 1e-14,
            n: 1.0,
            rs: None,
            bv: None,
            ibv: None,
            cjo: 1e-12,         // Default 1pF zero-bias junction capacitance
            vj: 0.8,            // Default 0.8V junction potential
            m: 0.5,             // Default 0.5 = abrupt junction grading coefficient
            tt: 1e-7,           // Default 1e-7 s = small transit time
            eg: 1.11,           // Default 1.11 eV bandgap voltage (Si)
            xti: 3.0,           // Default 3.0 IS temperature exponent
            tnom: TEMP_NOMINAL, // Model parameters are specified at 27 C
            ikf: None,          // No high-injection knee current by default
            isr: None,          // No recombination current by default
            nr: 2.0,            // Default 2.0 recombination emission coefficient
            kf: None,           // Flicker noise coefficient (noise analysis not implemented)
            af: None,           // Flicker noise exponent (noise analysis not implemented)
        }
    }
}

/// Symmetric conductance pattern between two terminals.
fn conductance_triples(a: usize, c: usize, g: Numeric) -> Triples<Numeric, 4> {
    Triples::new(&[(a, a, g), (c, c, g), (a, c, -g), (c, a, -g)])
}

/// Maximum exponential argument for the junction law.
/// exp(40) ≈ 2.4e17 stays finite in f64, so currents and conductances never overflow.
const EXP_ARG_LIMIT: Numeric = 40.0;

/// Exponential with linear extension beyond `EXP_ARG_LIMIT`.
///
/// Prevents `exp` overflow during Newton iterations when a trial voltage is far
/// from the solution (cf. junction voltage limiting in SPICE). The function is
/// continuous and monotonically increasing, so Newton still sees a valid
/// (finite) current/conductance pair.
fn limited_exp(arg: Numeric) -> Numeric {
    if arg > EXP_ARG_LIMIT {
        let e = Numeric::exp(EXP_ARG_LIMIT);
        e.mul_add(arg - EXP_ARG_LIMIT, e)
    } else {
        Numeric::exp(arg)
    }
}

/// Reverse breakdown current using exponential model.
///
/// When reverse voltage exceeds breakdown voltage (BV), current increases
/// exponentially. Model: `I_bd = -IBV * (exp(-(V_d + BV) / (N * V_T)) - 1)`
/// for `V_d < -BV`. The `-1` makes the current **continuous at the knee**
/// (zero at `V_d = -BV`, rising to `-IBV` one thermal voltage past it):
/// a discontinuous knee with a finite `IBV` can leave load lines with no
/// DC solution at all (the knee current must be suppliable through the
/// circuit resistance), which no Newton iteration can converge to.
fn breakdown_current(v_diode: Numeric, bv: Numeric, ibv: Numeric, n_vt: Numeric) -> Numeric {
    // Only conduct in reverse bias beyond breakdown
    if v_diode < -bv {
        let breakdown_arg = -(v_diode + bv) / n_vt;
        -ibv * (limited_exp(breakdown_arg) - Numeric::one())
    } else {
        Numeric::zero()
    }
}

/// Breakdown conductance (derivative of the breakdown current).
///
/// `g_bd = IBV / (N * V_T) * exp(-(V_d + BV) / (N * V_T))` for `V_d < -BV`.
fn breakdown_conductance(v_diode: Numeric, bv: Numeric, ibv: Numeric, n_vt: Numeric) -> Numeric {
    if v_diode < -bv {
        let breakdown_arg = -(v_diode + bv) / n_vt;
        (ibv / n_vt) * limited_exp(breakdown_arg)
    } else {
        Numeric::zero()
    }
}

/// Recombination current in the depletion region.
///
/// Models carrier recombination in the space-charge region:
/// I_rec = ISR * (exp(V_d / (NR * V_T)) - 1)
///
/// where:
/// - ISR: Recombination saturation current (A)
/// - NR: Recombination emission coefficient (typically 2.0)
/// - V_T: Thermal voltage `vt` (k·T/q of the circuit temperature)
///
/// This current component dominates at low forward bias voltages
/// and has a steeper exponential slope (NR ≈ 2) than diffusion current (N ≈ 1).
fn recombination_current(v_diode: Numeric, isr: Numeric, nr: Numeric, vt: Numeric) -> Numeric {
    let exp_arg = v_diode / (nr * vt);
    let exp_v = limited_exp(exp_arg);
    isr * (exp_v - Numeric::one())
}

/// Recombination conductance (derivative of recombination current).
///
/// g_rec = dI_rec/dV_d = ISR / (NR * V_T) * exp(V_d / (NR * V_T))
fn recombination_conductance(v_diode: Numeric, isr: Numeric, nr: Numeric, vt: Numeric) -> Numeric {
    let exp_arg = v_diode / (nr * vt);
    let exp_v = limited_exp(exp_arg);
    (isr * exp_v) / (nr * vt)
}

/// Junction depletion capacitance.
///
/// Models the voltage-dependent depletion layer capacitance:
/// C_j = CJO / (1 - V_d/VJ)^M for V_d < FC*VJ
/// C_j = CJO / (1 - FC)^(1+M) * (1 - FC*(1+M) + M*V_d/VJ) for V_d >= FC*VJ
///
/// where FC is the forward bias depletion capacitance coefficient (default 0.5).
/// The linearized region for V_d >= FC*VJ prevents singularity at V_d = VJ.
fn junction_capacitance(v_diode: Numeric, cjo: Numeric, vj: Numeric, m: Numeric) -> Numeric {
    const FC: Numeric = 0.5; // Forward bias coefficient

    let v_ratio = v_diode / vj;

    if v_ratio < FC {
        // Standard depletion capacitance formula
        let denom = Numeric::one() - v_ratio;
        cjo / denom.powf(m)
    } else {
        // Linearized region to prevent singularity
        let fc_factor = Numeric::one() - FC;
        let cjo_fc = cjo / fc_factor.powf(Numeric::one() + m);
        cjo_fc * m.mul_add(-v_ratio, fc_factor * (Numeric::one() + m))
    }
}

/// Diffusion capacitance (charge storage).
///
/// Models minority carrier charge storage in forward bias:
/// C_d = TT * dI_D/dV_D = TT * g_d
///
/// where TT is the transit time and g_d is the diffusion conductance.
fn diffusion_capacitance(
    v_diode: Numeric,
    is: Numeric,
    n: Numeric,
    tt: Numeric,
    vt: Numeric,
) -> Numeric {
    if v_diode > Numeric::zero() {
        let exp_arg = v_diode / (n * vt);
        let exp_v = limited_exp(exp_arg);
        let g_d = (is * exp_v) / (n * vt);
        tt * g_d
    } else {
        Numeric::zero()
    }
}

/// Total diode capacitance (depletion + diffusion).
///
/// Combines voltage-dependent depletion capacitance with diffusion capacitance.
/// Used in AC small-signal analysis.
pub fn total_capacitance(v_diode: Numeric, options: &DiodeOptions, vt: Numeric) -> Numeric {
    let c_depletion = junction_capacitance(v_diode, options.cjo, options.vj, options.m);
    let c_diffusion = diffusion_capacitance(v_diode, options.is, options.n, options.tt, vt);

    c_depletion + c_diffusion
}

/// Symmetric conductance index pattern between two terminals.
fn conductance_idx(a: usize, c: usize) -> StampIndices<4> {
    StampIndices::new(&[(a, a), (c, c), (a, c), (c, a)])
}

impl DiodeBundle {
    /// Creates a new `DiodeBundle` object.
    ///
    /// # Arguments
    ///
    /// * `name` - The name of the diode bundle.
    /// * `node0` - The name of the first node.
    /// * `node1` - The name of the second node.
    /// * `a` - The triples representing matrix A.
    /// * `b` - The pairs representing vector b.
    /// * `value` - The value of the diode.
    ///
    /// # Returns
    ///
    /// A new `DiodeBundle` object.
    ///
    /// # Arguments
    ///
    /// * `name` - The name of the diode bundle.
    /// * `anode` - The name of the first node.
    /// * `cathode` - The name of the second node.
    /// * `value` - The value of the diode.
    /// * `model_name` - Optional model name from `.model` directive.
    ///
    /// # Returns
    ///
    /// A new `DiodeBundle` object.
    pub fn new(
        name: Arc<str>,
        anode: Option<Variable>,
        cathode: Option<Variable>,
        value: Option<DiodeOptions>,
        model_name: Option<Arc<str>>,
    ) -> Self {
        let value = value.unwrap_or_default();

        Self {
            name,
            anode,
            cathode,
            value,
            ac_mode: None,
            model_name,
        }
    }

    /// Returns the name of the diode bundle.
    pub fn name(&self) -> Arc<str> {
        self.name.clone()
    }

    /// Set small-signal AC mode with given conductance and capacitance.
    pub const fn set_ac_mode(&mut self, g: Numeric, c: Numeric) {
        self.ac_mode = Some(DiodeACParams { g, c });
    }

    /// Clear AC mode, returning to nonlinear DC mode.
    pub const fn clear_ac_mode(&mut self) {
        self.ac_mode = None;
    }

    /// Check if diode is in AC small-signal mode.
    pub const fn is_in_ac_mode(&self) -> bool {
        self.ac_mode.is_some()
    }

    /// Returns AC small-signal triples including conductance and capacitive susceptance.
    ///
    /// Admittance: Y = G + jωC
    /// where G is small-signal conductance and C is junction + diffusion capacitance.
    /// Frequency-independent AC conductance stamp (`G`).
    pub fn ac_conductance_triples(&self) -> Triples<ComplexNumeric, 4> {
        use num::Complex;

        self.ac_mode.as_ref().map_or_else(
            || Triples::new(&[]),
            |params| self.stamp_ac_admittance(Complex::new(params.g, Numeric::zero())),
        )
    }

    /// Frequency-dependent AC susceptance stamp (`jωC`).
    pub fn ac_susceptance_triples(&self, freq: Numeric) -> Triples<ComplexNumeric, 4> {
        use num::Complex;

        self.ac_mode.as_ref().map_or_else(
            || Triples::new(&[]),
            |params| {
                let pi: Numeric = FloatConst::PI();
                let omega = Numeric::from(2.0) * pi * freq;
                let susceptance = omega * params.c; // B = ωC
                self.stamp_ac_admittance(Complex::new(Numeric::zero(), susceptance))
            },
        )
    }

    /// Stamp AC admittance matrix for diode at operating point.
    fn stamp_ac_admittance(&self, y: ComplexNumeric) -> Triples<ComplexNumeric, 4> {
        // Create admittance matrix stamps
        let stamp_both = |a_idx, c_idx| {
            let neg_y = -y;
            Triples::new(&[
                (a_idx, a_idx, y),
                (c_idx, c_idx, y),
                (a_idx, c_idx, neg_y),
                (c_idx, a_idx, neg_y),
            ])
        };
        let stamp_single = |idx| Triples::new(&[(idx, idx, y)]);

        match_two_terminal(
            self.a_idx(),
            self.c_idx(),
            stamp_both,
            stamp_single,
            stamp_single,
            || Triples::new(&[]),
        )
    }

    /// Compute small-signal conductance at operating point.
    ///
    /// Small-signal conductance g_d = dI/dV at the operating point.
    /// For a diode: g_d = (I_S / (n * V_T)) * exp(V_D / (n * V_T))
    /// In forward bias: g_d ≈ I_D / V_T
    /// In reverse bias: g_d ≈ I_S / V_T (very small)
    ///
    /// # Arguments
    ///
    /// * `i_d` - Diode current (A); the voltage argument is kept for API stability
    ///
    /// # Returns
    ///
    /// Small-signal conductance in Siemens
    pub fn small_signal_conductance(&self, _: Numeric, i_d: Numeric, vt: Numeric) -> Numeric {
        if i_d > Numeric::from(1e-12) {
            // Forward bias: g_d = I_D / V_T
            i_d / vt
        } else {
            // Reverse bias: use saturation current derivative
            self.value.is / vt
        }
    }

    /// Diode terminal voltage `v_a - v_c` (missing node = ground).
    fn junction_voltage(&self, x_vec: &[Numeric]) -> Numeric {
        let a_voltage = self.a_idx().map_or_else(Numeric::zero, |idx| x_vec[idx]);
        let c_voltage = self.c_idx().map_or_else(Numeric::zero, |idx| x_vec[idx]);
        a_voltage - c_voltage
    }

    /// Diffusion + recombination + breakdown at the given junction voltage.
    ///
    /// `vt` is the thermal voltage `k·T/q` of the circuit temperature.
    ///
    /// Returns `(total_current, total_conductance)`.
    fn evaluate(&self, v_diode: Numeric, vt: Numeric) -> (Numeric, Numeric) {
        // Forward diffusion - Shockley equation (overflow-safe exponential)
        let exp_v = limited_exp(v_diode / (self.value.n * vt));
        let forward_current = self.value.is * (exp_v - Numeric::one());
        let forward_cond = forward_current / (self.value.n * vt);

        // Recombination (if ISR is specified)
        let (recombination_current, recombination_cond) = self.value.isr.map_or_else(
            || (Numeric::zero(), Numeric::zero()),
            |isr| {
                let i = recombination_current(v_diode, isr, self.value.nr, vt);
                let g = recombination_conductance(v_diode, isr, self.value.nr, vt);
                (i, g)
            },
        );

        // Reverse breakdown (if parameters are specified)
        let (breakdown_current, breakdown_cond) =
            if let (Some(bv), Some(ibv)) = (self.value.bv, self.value.ibv) {
                let n_vt = self.value.n * vt;
                let i = breakdown_current(v_diode, bv, ibv, n_vt);
                let g = breakdown_conductance(v_diode, bv, ibv, n_vt);
                (i, g)
            } else {
                (Numeric::zero(), Numeric::zero())
            };

        (
            forward_current + recombination_current + breakdown_current,
            forward_cond + recombination_cond + breakdown_cond,
        )
    }

    /// Conductance stamps for a given total conductance.
    fn conductance_stamps(&self, total_cond: Numeric) -> Triples<Numeric, 4> {
        match_two_terminal(
            self.a_idx(),
            self.c_idx(),
            |a_idx, c_idx| conductance_triples(a_idx, c_idx, total_cond),
            |a_idx| Triples::new(&[(a_idx, a_idx, total_cond)]),
            |c_idx| Triples::new(&[(c_idx, c_idx, total_cond)]),
            || Triples::new(&[]),
        )
    }

    /// Newton companion-current stamps: `I_eq = I(v) - G(v)·v`, stamped as
    /// `-I_eq` (the MNA row is `g·v = -I_eq`).
    fn current_stamps(
        &self,
        v_diode: Numeric,
        total_current: Numeric,
        total_cond: Numeric,
    ) -> Pairs<Numeric, 2> {
        let ca = total_cond.mul_add(v_diode, -total_current);
        let cc = total_cond.mul_add(-v_diode, total_current);

        match_two_terminal(
            self.a_idx(),
            self.c_idx(),
            |a_idx, c_idx| Pairs::new(&[(a_idx, ca), (c_idx, cc)]),
            |a_idx| Pairs::new(&[(a_idx, ca)]),
            |c_idx| Pairs::new(&[(c_idx, cc)]),
            || Pairs::new(&[]),
        )
    }

    /// Returns the Jacobian and companion-current stamps from one evaluation.
    ///
    /// `vt` is the thermal voltage `k·T/q` of the circuit temperature.
    pub fn nonlinear_stamps(
        &self,
        x_vec: &[Numeric],
        vt: Numeric,
    ) -> (Triples<Numeric, 4>, Pairs<Numeric, 2>) {
        let v_diode = self.junction_voltage(x_vec);
        let (total_current, total_cond) = self.evaluate(v_diode, vt);
        (
            self.conductance_stamps(total_cond),
            self.current_stamps(v_diode, total_current, total_cond),
        )
    }

    /// Returns a reference to the triples representing matrix A.
    pub fn triples(&self, x_vec: &[Numeric]) -> Triples<Numeric, 4> {
        // Check AC mode first
        if let Some(params) = &self.ac_mode {
            // AC mode: conductance only (capacitance handled in complex domain)
            // Note: Capacitive susceptance jωC is added in get_ac_triples conversion
            return self.conductance_stamps(params.g);
        }

        self.nonlinear_stamps(x_vec, UT).0
    }

    /// Returns a reference to the triples representing matrix A.
    pub fn stamp_indices(&self) -> Option<StampIndices<4>> {
        match_two_terminal(
            self.a_idx(),
            self.c_idx(),
            |a_idx, c_idx| Some(conductance_idx(a_idx, c_idx)),
            |a_idx| Some(StampIndices::new(&[(a_idx, a_idx)])),
            |c_idx| Some(StampIndices::new(&[(c_idx, c_idx)])),
            || None,
        )
    }

    /// Returns a reference to the pairs representing vector b.
    pub fn pairs(&self, x_vec: &[Numeric]) -> Pairs<Numeric, 2> {
        self.nonlinear_stamps(x_vec, UT).1
    }

    pub fn a_idx(&self) -> Option<usize> {
        self.anode.as_ref().map(|v| v.idx())
    }

    pub fn c_idx(&self) -> Option<usize> {
        self.cathode.as_ref().map(|v| v.idx())
    }

    /// Returns the anode variable
    pub const fn anode(&self) -> Option<&Variable> {
        self.anode.as_ref()
    }

    /// Returns the cathode variable
    pub const fn cathode(&self) -> Option<&Variable> {
        self.cathode.as_ref()
    }

    /// Returns the diode options
    pub const fn options(&self) -> &DiodeOptions {
        &self.value
    }

    /// Returns the model name if a `.model` directive was found
    pub const fn model_name(&self) -> Option<&Arc<str>> {
        self.model_name.as_ref()
    }

    /// Resolve model parameters from the model registry and apply the
    /// temperature scaling.
    ///
    /// If a model name is set and found in the registry, the diode parameters
    /// are overridden; afterwards `is`, `vj` and `cjo` are scaled from the
    /// nominal temperature `tnom` (per-model `TNOM` in Celsius, default
    /// `TEMP_NOMINAL` = 27 C - the SPICE reference at which model parameters
    /// are specified) to the analysis temperature (`TEMP`):
    ///
    /// - `is` uses `n`, `eg`, `xti` (see [`is_temperature_factor`])
    /// - `vj`/`cjo` use `m` (see [`junction_temperature_scaling`])
    ///
    /// One-shot preparation: called exactly once during simulation setup,
    /// NOT inside `triples()` (performance critical path).
    pub fn resolve_model(&mut self, model_registry: &HashMap<String, ModelParams>) {
        if let Some(model_name) = &self.model_name
            && let Some(model_params) = model_registry.get(model_name.as_ref())
        {
            if let Some(is) = model_params.params.get("is").copied() {
                self.value.is = is;
            }
            if let Some(n) = model_params.params.get("n").copied() {
                self.value.n = n;
            }
            // Extract breakdown parameters from the parameter bag if present
            if let Some(bv) = model_params.params.get("bv").copied() {
                self.value.bv = Some(bv);
            }
            if let Some(ibv) = model_params.params.get("ibv").copied() {
                self.value.ibv = Some(ibv);
            }
            // Extract junction capacitance parameters
            if let Some(cjo) = model_params.params.get("cjo").copied() {
                self.value.cjo = cjo;
            }
            if let Some(vj) = model_params.params.get("vj").copied() {
                self.value.vj = vj;
            }
            if let Some(m) = model_params.params.get("m").copied() {
                self.value.m = m;
            }
            if let Some(tt) = model_params.params.get("tt").copied() {
                self.value.tt = tt;
            }
            // Extract temperature parameters
            if let Some(eg) = model_params.params.get("eg").copied() {
                self.value.eg = eg;
            }
            if let Some(xti) = model_params.params.get("xti").copied() {
                self.value.xti = xti;
            }
            // Extract high-injection parameters
            if let Some(ikf) = model_params.params.get("ikf").copied() {
                self.value.ikf = Some(ikf);
            }
            // Extract recombination parameters
            if let Some(isr) = model_params.params.get("isr").copied() {
                self.value.isr = Some(isr);
            }
            if let Some(nr) = model_params.params.get("nr").copied() {
                self.value.nr = nr;
            }
            // Extract noise parameters (stored for future noise analysis)
            if let Some(kf) = model_params.params.get("kf").copied() {
                self.value.kf = Some(kf);
            }
            if let Some(af) = model_params.params.get("af").copied() {
                self.value.af = Some(af);
            }
            // Nominal temperature is a SPICE model parameter given in Celsius.
            if let Some(tnom_celsius) = model_params.params.get("tnom").copied() {
                self.value.tnom = tnom_celsius + CELSIUS_OFFSET;
            }
        }
    }

    /// Applies the model-parameter temperature scaling (one-shot).
    ///
    /// Scales `is`, `vj` and `cjo` from the model reference temperature
    /// `self.value.tnom` (27 C by default) to the circuit temperature
    /// `temp` (kelvin). Called once during simulation setup, after
    /// [`Self::resolve_model`].
    pub fn apply_temperature(&mut self, temp: Numeric) {
        let tnom = self.value.tnom;
        self.value.is *=
            is_temperature_factor(temp, self.value.n, self.value.eg, self.value.xti, tnom);
        let (vj, cjo) =
            junction_temperature_scaling(temp, self.value.vj, self.value.cjo, self.value.m, tnom);
        self.value.vj = vj;
        self.value.cjo = cjo;
    }
}

/// Temperature factor for the saturation current, `IS(T)/IS(Tnom)`.
///
/// Standard SPICE diode scaling (ngspice `diotemp.c`):
///
/// ```text
/// IS(T)/IS(Tnom) = exp( (T/Tnom − 1)·EG/(N·Vt(T)) + XTI/N·ln(T/Tnom) )
/// ```
///
/// with `Vt(T) = k·T/q`. At the 27 C SPICE default temperature the factor is
/// exactly 1; below the nominal temperature it shrinks (e.g. ~0.334 at 20 C
/// for the default `N=1, EG=1.11, XTI=3` - parameters are specified at 27 C).
pub(crate) fn is_temperature_factor(
    temp: Numeric,
    n: Numeric,
    eg: Numeric,
    xti: Numeric,
    tnom: Numeric,
) -> Numeric {
    let t_ratio = temp / tnom;
    let vt = KB * temp / ELE_CHRG;
    let forward = (t_ratio - Numeric::one()) * eg / (n * vt);
    let generation = xti / n * t_ratio.ln();
    (forward + generation).exp()
}

/// Temperature scaling of the junction potential and capacitance.
///
/// Port of the ngspice `diotemp.c` equations (`tlevc = 0`, the SPICE3
/// default): the junction potential `VJ` and the zero-bias capacitance
/// `CJO` are rescaled from the nominal temperature `tnom` to the analysis
/// temperature `temp`, using a temperature-dependent silicon bandgap.
/// Returns the scaled `(vj, cjo)`.
pub(crate) fn junction_temperature_scaling(
    temp: Numeric,
    vj: Numeric,
    cjo: Numeric,
    m: Numeric,
    tnom: Numeric,
) -> (Numeric, Numeric) {
    let t = temp;
    // SPICE reference temperature (27 C) the equations are formulated around.
    let reftemp = TEMP_NOMINAL;
    let vt = KB * t / ELE_CHRG;
    let vtnom = KB * tnom / ELE_CHRG;
    let egfet = silicon_bandgap(t);
    let egfet1 = silicon_bandgap(tnom);

    let fact2 = t / reftemp;
    let arg = -egfet / (2.0 * KB * t) + JUNCTION_REF_FACTOR / (KB * (reftemp + reftemp));
    let pbfact = -2.0 * vt * ELE_CHRG.mul_add(arg, 1.5 * fact2.ln());
    let arg1 = -egfet1 / (KB * 2.0 * tnom) + JUNCTION_REF_FACTOR / (2.0 * KB * reftemp);
    let fact1 = tnom / reftemp;
    let pbfact1 = -2.0 * vtnom * ELE_CHRG.mul_add(arg1, 1.5 * fact1.ln());

    let pbo = (vj - pbfact1) / fact1;
    let gmaold = (vj - pbo) / pbo;
    let mut cjo_t = cjo / m.mul_add(JUNCTION_TEMP_COEFF.mul_add(tnom - reftemp, -gmaold), 1.0);
    let vj_t = fact2.mul_add(pbo, pbfact);
    let gmanew = (vj_t - pbo) / pbo;
    cjo_t *= m.mul_add(JUNCTION_TEMP_COEFF.mul_add(t - reftemp, -gmanew), 1.0);

    (vj_t, cjo_t)
}

/// Temperature-dependent silicon bandgap (eV), from ngspice `diotemp.c`.
fn silicon_bandgap(t: Numeric) -> Numeric {
    SILICON_BANDGAP_ZERO - SILICON_BANDGAP_ALPHA * t * t / (t + SILICON_BANDGAP_BETA)
}

#[cfg(test)]
mod tests;
