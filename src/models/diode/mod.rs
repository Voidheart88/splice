/// The Diode Module. As every module this module encapsulates everything regarding a diode bundle
/// This includes parsing from various formats as well as the conductance-behaviour.
///
/// The stamps are grouped by contribution: [`nonlinear`] holds the
/// solution-dependent junction stamps, [`reactive`] the frequency-dependent
/// small-signal capacitance.
pub mod serde;
pub mod spice;

pub mod help;
pub mod nonlinear;
mod reactive;

pub use reactive::total_capacitance;

pub use reactive::{diode_ac_admittance_triplets, diode_ac_params};

use std::sync::Arc;

use num::One;

use super::*;
use crate::frontends::spice::ModelParams;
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
            cjo: 0.0,           // Unstated = no depletion capacitance (reactive-free)
            vj: 0.8,            // Default 0.8V junction potential
            m: 0.5,             // Default 0.5 = abrupt junction grading coefficient
            tt: 0.0,            // Unstated = no diffusion capacitance (reactive-free)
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

impl DiodeBundle {
    /// Creates a new `DiodeBundle` object.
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
        diode_resolve_model(self.model_name.as_deref(), model_registry, &mut self.value);
    }

    /// Applies the model-parameter temperature scaling (one-shot).
    ///
    /// Scales `is`, `vj` and `cjo` from the model reference temperature
    /// `self.value.tnom` (27 C by default) to the circuit temperature
    /// `temp` (kelvin). Called once during simulation setup, after
    /// [`Self::resolve_model`].
    pub fn apply_temperature(&mut self, temp: Numeric) {
        diode_apply_temperature(&mut self.value, temp);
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
pub fn is_temperature_factor(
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
pub fn junction_temperature_scaling(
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

impl DiodeBundle {
    /// Small-signal conductance and capacitance at the operating point `v_d`.
    pub fn ac_params(&self, v_d: Numeric, temp: Numeric) -> (Numeric, Numeric) {
        diode_ac_params(&self.value, v_d, temp)
    }
}

/// Resolves a diode's model parameters from the registry.
///
/// Free function (the established free-function pattern): the device store's
/// setup path calls it per diode, the [`DiodeBundle`] method delegates to it.
/// `model_name` is `None` for instance-parameter diodes; an unknown model
/// name leaves the options untouched.
pub fn diode_resolve_model(
    model_name: Option<&str>,
    model_registry: &HashMap<String, ModelParams>,
    options: &mut DiodeOptions,
) {
    if let Some(model_name) = model_name
        && let Some(model_params) = model_registry.get(model_name).or_else(|| {
            model_registry
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(model_name))
                .map(|(_, value)| value)
        })
    {
        if let Some(is) = model_params.params.get("is").copied() {
            options.is = is;
        }
        if let Some(n) = model_params.params.get("n").copied() {
            options.n = n;
        }
        // Extract breakdown parameters from the parameter bag if present
        if let Some(bv) = model_params.params.get("bv").copied() {
            options.bv = Some(bv);
        }
        if let Some(ibv) = model_params.params.get("ibv").copied() {
            options.ibv = Some(ibv);
        }
        // Extract junction capacitance parameters
        if let Some(cjo) = model_params.params.get("cjo").copied() {
            options.cjo = cjo;
        }
        if let Some(vj) = model_params.params.get("vj").copied() {
            options.vj = vj;
        }
        if let Some(m) = model_params.params.get("m").copied() {
            options.m = m;
        }
        if let Some(tt) = model_params.params.get("tt").copied() {
            options.tt = tt;
        }
        // Extract temperature parameters
        if let Some(eg) = model_params.params.get("eg").copied() {
            options.eg = eg;
        }
        if let Some(xti) = model_params.params.get("xti").copied() {
            options.xti = xti;
        }
        // Extract series resistance
        if let Some(rs) = model_params.params.get("rs").copied() {
            options.rs = Some(rs);
        }
        // Extract high-injection parameters
        if let Some(ikf) = model_params.params.get("ikf").copied() {
            options.ikf = Some(ikf);
        }
        // Extract recombination parameters
        if let Some(isr) = model_params.params.get("isr").copied() {
            options.isr = Some(isr);
        }
        if let Some(nr) = model_params.params.get("nr").copied() {
            options.nr = nr;
        }
        // Extract noise parameters (stored for future noise analysis)
        if let Some(kf) = model_params.params.get("kf").copied() {
            options.kf = Some(kf);
        }
        if let Some(af) = model_params.params.get("af").copied() {
            options.af = Some(af);
        }
        // Nominal temperature is a SPICE model parameter given in Celsius.
        if let Some(tnom_celsius) = model_params.params.get("tnom").copied() {
            options.tnom = tnom_celsius + CELSIUS_OFFSET;
        }
    }
}

/// Applies the model-parameter temperature scaling to a diode's options.
///
/// Free function twin of [`DiodeBundle::apply_temperature`]: the device
/// store's setup path calls it per diode, the bundle method delegates.
pub fn diode_apply_temperature(options: &mut DiodeOptions, temp: Numeric) {
    let tnom = options.tnom;
    options.is *= is_temperature_factor(temp, options.n, options.eg, options.xti, tnom);
    let (vj, cjo) = junction_temperature_scaling(temp, options.vj, options.cjo, options.m, tnom);
    options.vj = vj;
    options.cjo = cjo;
}

#[cfg(test)]
mod tests;
