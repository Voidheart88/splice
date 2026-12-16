//! BJT Gummel-Poon model with full NPN/PNP support.
use std::sync::Arc;

use super::super::*;
use crate::frontends::spice::{ModelParams, ModelType};
use crate::models::spice_utils::limited_exp;
use crate::models::terminal_utils::match_three_terminal;
use crate::spot::BJT_MIN_JUNCTION_VOLTAGE;
use crate::spot::*;

/// BJT transistor type
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum TransistorType {
    #[default]
    Npn, // NPN transistor
    Pnp, // PNP transistor
}

impl TransistorType {
    /// Get the sign multiplier for transistor type
    /// NPN: +1.0, PNP: -1.0
    pub const fn sign(&self) -> Numeric {
        match self {
            Self::Npn => 1.0,
            Self::Pnp => -1.0,
        }
    }
}

/// Small-signal hybrid-π parameters for AC analysis
#[derive(Debug, Clone, PartialEq, PartialOrd, Default)]
pub struct BJTACParams {
    pub gm: Numeric,  // Transconductance
    pub gpi: Numeric, // Base-emitter conductance (1/r_π)
    pub go: Numeric,  // Output conductance (1/r_o)
}

/// A structure representing a BJT.
#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub struct Bjt0Bundle {
    name: Arc<str>,
    base: Option<Variable>,
    collector: Option<Variable>,
    emitter: Option<Variable>,
    value: Bjt0Options,
    ac_mode: Option<BJTACParams>, // Small-signal parameters (None = nonlinear mode)
    model_name: Option<Arc<str>>, // Model name from .model directive
}

/// Gummel-Poon BJT model parameters (P0-P1: DC + leakage parameters)
#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub struct Bjt0Options {
    // Transistor type
    pub(crate) transistor_type: TransistorType, // NPN or PNP
    // Transport model parameters
    pub(crate) is: Numeric,            // IS - Transport saturation current
    pub(crate) n: Numeric,             // NF - Forward emission coefficient
    pub(crate) beta: Numeric,          // BF - Ideal forward beta
    pub(crate) early_voltage: Numeric, // VAF - Forward Early voltage
    // P0 additions: Reverse operation parameters
    pub(crate) br: Numeric,  // BR - Ideal reverse beta
    pub(crate) nr: Numeric,  // NR - Reverse emission coefficient
    pub(crate) var: Numeric, // VAR - Reverse Early voltage
    // P0 additions: High-current effects
    pub(crate) ikf: Option<Numeric>, // IKF - Forward beta high-current roll-off
    pub(crate) ikr: Option<Numeric>, // IKR - Reverse beta high-current roll-off
    // P0 additions: Ohmic resistances
    pub(crate) rb: Option<Numeric>, // RB - Zero-bias base resistance
    pub(crate) re: Option<Numeric>, // RE - Emitter resistance
    pub(crate) rc: Option<Numeric>, // RC - Collector resistance
    // P1 additions: Leakage currents (space-charge region recombination)
    pub(crate) ise: Option<Numeric>, // ISE - B-E leakage saturation current
    pub(crate) isc: Option<Numeric>, // ISC - B-C leakage saturation current
    pub(crate) ne: Numeric,          // NE - B-E leakage emission coefficient (default 1.5)
    pub(crate) nc: Numeric,          // NC - B-C leakage emission coefficient (default 2.0)
    // P1 additions: Junction capacitances (depletion + diffusion)
    pub(crate) cje: Option<Numeric>, // CJE - B-E zero-bias depletion capacitance
    pub(crate) cjc: Option<Numeric>, // CJC - B-C zero-bias depletion capacitance
    pub(crate) vje: Numeric,         // VJE - B-E built-in potential (default 0.75V)
    pub(crate) vjc: Numeric,         // VJC - B-C built-in potential (default 0.75V)
    pub(crate) mje: Numeric,         // MJE - B-E junction exponential factor (default 0.33)
    pub(crate) mjc: Numeric,         // MJC - B-C junction exponential factor (default 0.33)
    // P1 additions: Transit times (diffusion capacitance)
    pub(crate) tf: Option<Numeric>, // TF - Ideal forward transit time
    pub(crate) tr: Option<Numeric>, // TR - Ideal reverse transit time
    // P2 additions: Temperature modeling
    pub(crate) xti: Numeric,  // XTI - IS temperature exponent (default 3.0)
    pub(crate) eg: Numeric,   // EG - Bandgap voltage (default 1.11 eV for Si)
    pub(crate) tnom: Numeric, // TNOM - Nominal temperature (default 27°C = 300.15K)
    // P2 additions: Bias-dependent transit time (Gummel-Poon charge control)
    pub(crate) xtf: Option<Numeric>, // XTF - Coefficient for bias-dependent TF
    pub(crate) vtf: Option<Numeric>, // VTF - Voltage parameter for TF modulation
    pub(crate) itf: Option<Numeric>, // ITF - Current parameter for TF modulation
    pub(crate) ptf: Option<Numeric>, // PTF - Excess phase at Vbe=0
    // P2 additions: Flicker noise coefficients (stored for future noise analysis)
    pub(crate) kf: Option<Numeric>, // KF - Flicker noise coefficient
    pub(crate) af: Option<Numeric>, // AF - Flicker noise exponent
    // P2 additions: Substrate capacitance (for integrated BJTs)
    pub(crate) cjs: Option<Numeric>, // CJS - Zero-bias collector-substrate capacitance
    pub(crate) mjs: Numeric,         // MJS - Substrate junction grading coefficient (default 0.5)
    pub(crate) vjs: Numeric,         // VJS - Substrate built-in potential (default 0.75V)
}

impl Default for Bjt0Options {
    fn default() -> Self {
        Self {
            transistor_type: TransistorType::default(), // Default NPN
            is: 1e-16,                                  // Default IS (transport saturation current)
            n: 1.0,                                     // Default NF (forward emission coefficient)
            beta: 100.0,                                // Default BF (forward beta)
            early_voltage: 100.0,                       // Default VAF (forward Early voltage)
            br: 1.0,                                    // Default BR (reverse beta)
            nr: 1.0,                                    // Default NR (reverse emission coefficient)
            var: 100.0,                                 // Default VAR (reverse Early voltage)
            ikf: None,                                  // No forward beta roll-off by default
            ikr: None,                                  // No reverse beta roll-off by default
            rb: None,                                   // No base resistance by default
            re: None,                                   // No emitter resistance by default
            rc: None,                                   // No collector resistance by default
            ise: None,                                  // No B-E leakage by default
            isc: None,                                  // No B-C leakage by default
            ne: 1.5,                                    // Default NE (B-E leakage emission coeff)
            nc: 2.0,                                    // Default NC (B-C leakage emission coeff)
            cje: None,                                  // No B-E depletion capacitance by default
            cjc: None,                                  // No B-C depletion capacitance by default
            vje: 0.75,                                  // Default VJE (B-E built-in potential)
            vjc: 0.75,                                  // Default VJC (B-C built-in potential)
            mje: 0.33,                                  // Default MJE (B-E grading coefficient)
            mjc: 0.33,                                  // Default MJC (B-C grading coefficient)
            tf: None,                                   // No forward transit time by default
            tr: None,                                   // No reverse transit time by default
            // P2 defaults: Temperature and advanced effects
            xti: 3.0,     // Default XTI (IS temperature exponent)
            eg: 1.11,     // Default EG (Si bandgap at 0K)
            tnom: 300.15, // Default TNOM (27°C in Kelvin)
            xtf: None,    // No bias-dependent TF by default
            vtf: None,    // No voltage modulation of TF
            itf: None,    // No current modulation of TF
            ptf: None,    // No excess phase by default
            kf: None,     // No flicker noise by default
            af: None,     // No flicker noise exponent by default
            cjs: None,    // No substrate capacitance by default
            mjs: 0.5,     // Default MJS (substrate grading coeff)
            vjs: 0.75,    // Default VJS (substrate built-in potential)
        }
    }
}

/// Junction evaluation of the Ebers-Moll BJT at one bias point
/// (NPN-normalized; polarity is applied when stamping).
#[derive(Debug, Clone, Copy)]
struct BjtEvaluation {
    /// Base-emitter junction voltage (normalized).
    v_be: Numeric,
    /// Base-collector junction voltage (normalized).
    v_bc: Numeric,
    /// B-E diode current.
    i_be: Numeric,
    /// B-C diode current.
    i_bc: Numeric,
    /// B-E diffusion conductance.
    g_be: Numeric,
    /// B-C diffusion conductance.
    g_bc: Numeric,
    /// B-E leakage current.
    i_le_be: Numeric,
    /// B-C leakage current.
    i_le_bc: Numeric,
    /// B-E leakage conductance.
    g_le_be: Numeric,
    /// B-C leakage conductance.
    g_le_bc: Numeric,
}

/// Conductance derivatives for the Ebers-Moll BJT model.
#[derive(Debug, Clone, Copy)]
struct BjtConductances {
    beta: Numeric,
    br: Numeric,
    /// Diffusion conductance of the B-E junction.
    gcc: Numeric,
    /// Diffusion conductance of the B-C junction.
    gec: Numeric,
    /// Leakage conductance of the B-E junction.
    gle_be: Numeric,
    /// Leakage conductance of the B-C junction.
    gle_bc: Numeric,
}

impl BjtConductances {
    /// Full 3x3 derivative matrix when all terminals are connected.
    fn all(self, b: usize, c: usize, e: usize) -> Triples<Numeric, 16> {
        let (d_ib_dvb, d_ib_dvc, d_ib_dve) = self.ib_derivatives();
        let (d_ic_dvb, d_ic_dvc, d_ic_dve) = self.ic_derivatives();
        let (d_ie_dvb, d_ie_dvc, d_ie_dve) = self.ie_derivatives();
        Triples::new(&[
            (b, b, d_ib_dvb),
            (b, c, d_ib_dvc),
            (b, e, d_ib_dve),
            (c, b, d_ic_dvb),
            (c, c, d_ic_dvc),
            (c, e, d_ic_dve),
            (e, b, d_ie_dvb),
            (e, c, d_ie_dvc),
            (e, e, d_ie_dve),
        ])
    }

    /// Base/collector derivative block with the emitter grounded.
    fn first_second(self, b: usize, c: usize) -> Triples<Numeric, 16> {
        let (d_ib_dvb, d_ib_dvc, _) = self.ib_derivatives();
        let (d_ic_dvb, d_ic_dvc, _) = self.ic_derivatives();
        Triples::new(&[
            (b, b, d_ib_dvb),
            (b, c, d_ib_dvc),
            (c, b, d_ic_dvb),
            (c, c, d_ic_dvc),
        ])
    }

    /// Base/emitter derivative block with the collector grounded.
    fn first_third(self, b: usize, e: usize) -> Triples<Numeric, 16> {
        let beta = self.beta;
        let d_ib_dvb = self.gcc + self.gle_be;
        let d_ib_dve = -self.gcc - self.gle_be;
        let d_ie_dvb = beta.mul_add(-self.gcc, self.gle_be) - self.gcc;
        let d_ie_dve = beta.mul_add(self.gcc, self.gcc + self.gle_be);
        Triples::new(&[
            (b, b, d_ib_dvb),
            (b, e, d_ib_dve),
            (e, b, d_ie_dvb),
            (e, e, d_ie_dve),
        ])
    }

    fn ib_derivatives(self) -> (Numeric, Numeric, Numeric) {
        let d_dvb = self.gcc + self.gec + self.gle_be + self.gle_bc;
        let d_dvc = -self.gec - self.gle_bc;
        let d_dve = -self.gcc - self.gle_be;
        (d_dvb, d_dvc, d_dve)
    }

    fn ic_derivatives(self) -> (Numeric, Numeric, Numeric) {
        let transport = self.beta * self.gcc;
        let reverse = (self.br + 1.0).mul_add(self.gec, self.gle_bc);
        (transport - reverse, reverse, -transport)
    }

    fn ie_derivatives(self) -> (Numeric, Numeric, Numeric) {
        let transport = (self.beta + 1.0) * self.gcc;
        let d_dvb = self.br.mul_add(self.gec, self.gle_be - transport);
        let d_dvc = -self.br * self.gec;
        let d_dve = transport + self.gle_be;
        (d_dvb, d_dvc, d_dve)
    }
}

/// BJT base-emitter leakage current (space-charge region recombination).
///
/// Models carrier recombination in the B-E depletion region:
/// I_le_be = ISE * (exp(V_be / (NE * V_T)) - 1)
///
/// `vt` is the thermal voltage `k·T/q` of the circuit temperature.
fn be_leakage_current(v_be: Numeric, ise: Numeric, ne: Numeric, vt: Numeric) -> Numeric {
    let exp_arg = v_be / (ne * vt);
    let exp_v = limited_exp(exp_arg);
    ise * (exp_v - Numeric::one())
}

/// BJT base-emitter leakage conductance.
fn be_leakage_conductance(v_be: Numeric, ise: Numeric, ne: Numeric, vt: Numeric) -> Numeric {
    let exp_arg = v_be / (ne * vt);
    let exp_v = limited_exp(exp_arg);
    (ise * exp_v) / (ne * vt)
}

/// BJT base-collector leakage current.
fn bc_leakage_current(v_bc: Numeric, isc: Numeric, nc: Numeric, vt: Numeric) -> Numeric {
    let exp_arg = v_bc / (nc * vt);
    let exp_v = limited_exp(exp_arg);
    isc * (exp_v - Numeric::one())
}

/// BJT base-collector leakage conductance.
fn bc_leakage_conductance(v_bc: Numeric, isc: Numeric, nc: Numeric, vt: Numeric) -> Numeric {
    let exp_arg = v_bc / (nc * vt);
    let exp_v = limited_exp(exp_arg);
    (isc * exp_v) / (nc * vt)
}

/// Base-emitter leakage current and conductance (zero without ISE).
fn be_leakage(v_be: Numeric, ise: Option<Numeric>, ne: Numeric, vt: Numeric) -> (Numeric, Numeric) {
    ise.map_or_else(
        || (Numeric::zero(), Numeric::zero()),
        |ise| {
            (
                be_leakage_current(v_be, ise, ne, vt),
                be_leakage_conductance(v_be, ise, ne, vt),
            )
        },
    )
}

/// Base-collector leakage current and conductance (zero without ISC).
fn bc_leakage(v_bc: Numeric, isc: Option<Numeric>, nc: Numeric, vt: Numeric) -> (Numeric, Numeric) {
    isc.map_or_else(
        || (Numeric::zero(), Numeric::zero()),
        |isc| {
            (
                bc_leakage_current(v_bc, isc, nc, vt),
                bc_leakage_conductance(v_bc, isc, nc, vt),
            )
        },
    )
}

/// Small-signal conductances for the hybrid-π AC model.
#[derive(Debug, Clone, Copy)]
struct AcConductances {
    gpi: Numeric,
    go: Numeric,
    gm: Numeric,
}

impl AcConductances {
    /// Full small-signal matrix when all terminals are connected.
    fn all(self, b: usize, c: usize, e: usize) -> Triples<Numeric, 16> {
        let (gpi, go, gm) = (self.gpi, self.go, self.gm);
        Triples::new(&[
            // Base-emitter conductance
            (b, b, gpi),
            (e, e, gpi),
            (b, e, -gpi),
            (e, b, -gpi),
            // Collector-emitter output conductance
            (c, c, go),
            (e, e, go),
            (c, e, -go),
            (e, c, -go),
            // VCCS: gm * v_be from collector to emitter
            (c, b, gm),
            (c, e, -gm),
            (e, b, -gm),
            (e, e, gm),
        ])
    }

    /// Base/emitter block with the collector grounded.
    fn first_third(self, b: usize, e: usize) -> Triples<Numeric, 16> {
        Triples::new(&[
            (b, b, self.gpi),
            (e, e, self.gpi),
            (b, e, -self.gpi),
            (e, b, -self.gpi),
        ])
    }

    /// Base/collector block with the emitter grounded.
    fn first_second(self, b: usize, c: usize) -> Triples<Numeric, 16> {
        // VCCS with emitter at ground
        Triples::new(&[(b, b, self.gpi), (c, c, self.go), (c, b, self.gm)])
    }
}

impl Bjt0Bundle {
    pub fn new(
        name: Arc<str>,
        base: Option<Variable>,
        collector: Option<Variable>,
        emitter: Option<Variable>,
        value: Option<Bjt0Options>,
        model_name: Option<Arc<str>>,
    ) -> Self {
        let value = value.unwrap_or_default();

        Self {
            name,
            base,
            collector,
            emitter,
            value,
            ac_mode: None,
            model_name,
        }
    }

    // Accessors for testing and external use
    pub const fn base(&self) -> Option<&Variable> {
        self.base.as_ref()
    }
    pub const fn collector(&self) -> Option<&Variable> {
        self.collector.as_ref()
    }
    pub const fn emitter(&self) -> Option<&Variable> {
        self.emitter.as_ref()
    }
    pub const fn options(&self) -> &Bjt0Options {
        &self.value
    }

    /// Returns the name of the diode bundle.
    pub fn name(&self) -> Arc<str> {
        self.name.clone()
    }

    /// Set small-signal AC mode parameters
    pub const fn set_ac_mode(&mut self, params: BJTACParams) {
        self.ac_mode = Some(params);
    }

    /// Clear AC mode, returning to nonlinear operation
    pub const fn clear_ac_mode(&mut self) {
        self.ac_mode = None;
    }

    /// Check if the BJT is in AC mode
    pub const fn is_in_ac_mode(&self) -> bool {
        self.ac_mode.is_some()
    }

    /// Returns the model name if a `.model` directive was found
    pub const fn model_name(&self) -> Option<&Arc<str>> {
        self.model_name.as_ref()
    }

    /// Resolve model parameters from the model registry.
    /// If a model name is set and found in the registry, overrides BJT parameters.
    /// Called once during simulation setup, NOT inside `triples()` (performance critical path).
    pub fn resolve_model(&mut self, model_registry: &HashMap<String, ModelParams>) {
        if let Some(model_name) = &self.model_name
            && let Some(model_params) = model_registry.get(model_name.as_ref())
        {
            // Set transistor type from model type
            if model_params.model_type == ModelType::Pnp {
                self.value.transistor_type = TransistorType::Pnp;
            } else {
                self.value.transistor_type = TransistorType::Npn;
            }

            // Extract DC transport model parameters
            if let Some(bf) = model_params.params.get("bf").copied() {
                self.value.beta = bf;
            }
            if let Some(br) = model_params.params.get("br").copied() {
                self.value.br = br;
            }
            if let Some(nf) = model_params.params.get("nf").copied() {
                self.value.n = nf;
            }
            if let Some(nr) = model_params.params.get("nr").copied() {
                self.value.nr = nr;
            }
            if let Some(vaf) = model_params.params.get("vaf").copied() {
                self.value.early_voltage = vaf;
            }
            if let Some(var) = model_params.params.get("var").copied() {
                self.value.var = var;
            }
            // Extract high-current parameters
            if let Some(ikf) = model_params.params.get("ikf").copied() {
                self.value.ikf = Some(ikf);
            }
            if let Some(ikr) = model_params.params.get("ikr").copied() {
                self.value.ikr = Some(ikr);
            }
            // Extract ohmic resistances
            if let Some(rb) = model_params.params.get("rb").copied() {
                self.value.rb = Some(rb);
            }
            if let Some(rbm) = model_params.params.get("rbm").copied() {
                self.value.rb = Some(rbm); // Use rbm as minimum rb
            }
            if let Some(re) = model_params.params.get("re").copied() {
                self.value.re = Some(re);
            }
            if let Some(rc) = model_params.params.get("rc").copied() {
                self.value.rc = Some(rc);
            }
            // Extract P1 leakage parameters
            if let Some(ise) = model_params.params.get("ise").copied() {
                self.value.ise = Some(ise);
            }
            if let Some(isc) = model_params.params.get("isc").copied() {
                self.value.isc = Some(isc);
            }
            if let Some(ne) = model_params.params.get("ne").copied() {
                self.value.ne = ne;
            }
            if let Some(nc) = model_params.params.get("nc").copied() {
                self.value.nc = nc;
            }
            // Extract P1 junction capacitance parameters
            if let Some(cje) = model_params.params.get("cje").copied() {
                self.value.cje = Some(cje);
            }
            if let Some(cjc) = model_params.params.get("cjc").copied() {
                self.value.cjc = Some(cjc);
            }
            if let Some(vje) = model_params.params.get("vje").copied() {
                self.value.vje = vje;
            }
            if let Some(vjc) = model_params.params.get("vjc").copied() {
                self.value.vjc = vjc;
            }
            if let Some(mje) = model_params.params.get("mje").copied() {
                self.value.mje = mje;
            }
            if let Some(mjc) = model_params.params.get("mjc").copied() {
                self.value.mjc = mjc;
            }
            // Extract transit time parameters
            if let Some(tf) = model_params.params.get("tf").copied() {
                self.value.tf = Some(tf);
            }
            if let Some(tr) = model_params.params.get("tr").copied() {
                self.value.tr = Some(tr);
            }
            // Extract P2 temperature parameters
            if let Some(xti) = model_params.params.get("xti").copied() {
                self.value.xti = xti;
            }
            if let Some(eg) = model_params.params.get("eg").copied() {
                self.value.eg = eg;
            }
            if let Some(tnom) = model_params.params.get("tnom").copied() {
                self.value.tnom = tnom;
            }
            // Extract P2 bias-dependent transit time parameters
            if let Some(xtf) = model_params.params.get("xtf").copied() {
                self.value.xtf = Some(xtf);
            }
            if let Some(vtf) = model_params.params.get("vtf").copied() {
                self.value.vtf = Some(vtf);
            }
            if let Some(itf) = model_params.params.get("itf").copied() {
                self.value.itf = Some(itf);
            }
            if let Some(ptf) = model_params.params.get("ptf").copied() {
                self.value.ptf = Some(ptf);
            }
            // Extract P2 noise parameters
            if let Some(kf) = model_params.params.get("kf").copied() {
                self.value.kf = Some(kf);
            }
            if let Some(af) = model_params.params.get("af").copied() {
                self.value.af = Some(af);
            }
            // Extract P2 substrate capacitance parameters
            if let Some(cjs) = model_params.params.get("cjs").copied() {
                self.value.cjs = Some(cjs);
            }
            if let Some(mjs) = model_params.params.get("mjs").copied() {
                self.value.mjs = mjs;
            }
            if let Some(vjs) = model_params.params.get("vjs").copied() {
                self.value.vjs = vjs;
            }
        }
    }

    /// Compute small-signal hybrid-π parameters at operating point.
    ///
    /// The simplified hybrid-π model derives parameters from currents;
    /// `vt` is the thermal voltage of the circuit temperature.
    pub fn small_signal_params(
        &self,
        v_ce: Numeric,
        i_c: Numeric,
        i_b: Numeric,
        vt: Numeric,
    ) -> BJTACParams {
        let gm = i_c / vt;
        let gpi = i_b / vt; // or gm / beta

        // Use forward Early voltage for normal operation (V_ce > 0)
        // Use reverse Early voltage for inverse operation (V_ce < 0)
        let early_v = if v_ce >= Numeric::zero() {
            self.value.early_voltage
        } else {
            self.value.var
        };

        let go = if early_v > Numeric::zero() {
            i_c.abs() / early_v
        } else {
            Numeric::from(1e-6) // Default small output conductance
        };

        BJTACParams { gm, gpi, go }
    }

    /// Evaluates both junction diodes at the solution `x_vec`.
    ///
    /// `vt` is the thermal voltage `k·T/q` of the circuit temperature.
    fn evaluate(&self, x_vec: &[Numeric], vt: Numeric) -> BjtEvaluation {
        use num::Zero;

        let sign = self.value.transistor_type.sign();
        let v_base = self.b_idx().map_or_else(Numeric::zero, |idx| x_vec[idx]);
        let v_collector = self.c_idx().map_or_else(Numeric::zero, |idx| x_vec[idx]);
        let v_emitter = self.e_idx().map_or_else(Numeric::zero, |idx| x_vec[idx]);

        // For PNP: V_BE and V_BC are negative when forward-biased
        let v_be = (v_base - v_emitter) * sign;
        let v_bc = (v_base - v_collector) * sign;

        let is = self.value.is;
        let vte = self.value.n * vt;

        // Diffusion current and conductance of one junction.
        let junction = |v: Numeric| {
            if v > BJT_MIN_JUNCTION_VOLTAGE {
                let e = Numeric::exp((v / vte).min(MAX_JUNCTION_EXPONENT));
                (is * (e - Numeric::one()) * sign, is * e / vte)
            } else {
                (Numeric::zero(), is / vte)
            }
        };
        let (i_be, g_be) = junction(v_be);
        let (i_bc, g_bc) = junction(v_bc);

        // Leakage diodes (if parameters specified)
        let (i_le_be, g_le_be) = be_leakage(v_be, self.value.ise, self.value.ne, vt);
        let (i_le_bc, g_le_bc) = bc_leakage(v_bc, self.value.isc, self.value.nc, vt);

        BjtEvaluation {
            v_be,
            v_bc,
            i_be,
            i_bc,
            g_be,
            g_bc,
            i_le_be,
            i_le_bc,
            g_le_be,
            g_le_bc,
        }
    }

    /// Returns the Jacobian and companion-current stamps from one evaluation.
    ///
    /// In AC mode only the small-signal Jacobian is meaningful, so the pairs
    /// are empty. `vt` is the thermal voltage `k·T/q`.
    pub fn nonlinear_stamps(
        &self,
        x_vec: &[Numeric],
        vt: Numeric,
    ) -> (Triples<Numeric, 16>, Pairs<Numeric, 3>) {
        if let Some(params) = &self.ac_mode {
            return (self.ac_triples(params), Pairs::new(&[]));
        }
        let eval = self.evaluate(x_vec, vt);
        (self.triples_from(&eval), self.pairs_from(&eval))
    }

    /// Returns NR Jacobian stamps for Ebers-Moll BJT (supports both NPN and PNP).
    pub fn triples(&self, x_vec: &[Numeric]) -> Triples<Numeric, 16> {
        // Check for AC mode first
        if let Some(params) = &self.ac_mode {
            return self.ac_triples(params);
        }

        self.triples_from(&self.evaluate(x_vec, UT))
    }

    /// Jacobian stamps for an evaluated bias point.
    fn triples_from(&self, eval: &BjtEvaluation) -> Triples<Numeric, 16> {
        use num::Zero;

        // KCL with currents into nodes:
        // Use standard Ebers-Moll: Icc=Is(exp(Vbe/Vt)-1), Iec=Is(exp(Vbc/Vt)-1)
        // Ib = Icc/beta + Iec/br + I_le_be + I_le_bc
        let cond = BjtConductances {
            beta: self.value.beta,
            br: self.value.br,
            gcc: eval.g_be,
            gec: eval.g_bc,
            gle_be: eval.g_le_be,
            gle_bc: eval.g_le_bc,
        };

        match_three_terminal(self.b_idx(), self.c_idx(), self.e_idx())
            .all(move |b, c, e| {
                // Ib = Icc/beta + Iec/br
                // Ic = Icc - Iec*(1+1/br)
                // Ie = -Icc*(1+1/beta) + Iec
                cond.all(b, c, e)
            })
            .first_second(move |b, c| cond.first_second(b, c))
            .first_third(move |b, e| cond.first_third(b, e))
            .second_third(move |c, e| {
                Triples::new(&[(c, c, Numeric::zero()), (e, e, Numeric::zero())])
            })
            .first_only(move |b| Triples::new(&[(b, b, Numeric::zero())]))
            .second_only(move |c| Triples::new(&[(c, c, Numeric::zero())]))
            .third_only(move |e| Triples::new(&[(e, e, Numeric::zero())]))
            .none(move || Triples::new(&[]))
            .build()
    }

    /// Returns AC small-signal triples for hybrid-π model.
    ///
    /// The hybrid-π model consists of:
    /// - Base-emitter conductance `gpi`
    /// - Output conductance `go` between collector and emitter
    /// - Voltage-controlled current source `gm * v_be` from collector to emitter
    fn ac_triples(&self, params: &BJTACParams) -> Triples<Numeric, 16> {
        // Copy parameters to avoid lifetime issues with closures
        let ac = AcConductances {
            gpi: params.gpi,
            go: params.go,
            gm: params.gm,
        };

        match_three_terminal(self.b_idx(), self.c_idx(), self.e_idx())
            .all(move |b, c, e| {
                // Base-emitter, output, and VCCS conductances
                ac.all(b, c, e)
            })
            .first_second(move |b, c| ac.first_second(b, c))
            .first_third(move |b, e| ac.first_third(b, e))
            .second_third(move |c, e| {
                // Collector and emitter connected, base grounded
                Triples::new(&[(c, c, ac.go), (e, e, ac.go), (c, e, -ac.go), (e, c, -ac.go)])
            })
            .first_only(move |b| Triples::new(&[(b, b, ac.gpi)]))
            .second_only(move |c| Triples::new(&[(c, c, ac.go)]))
            .third_only(move |e| Triples::new(&[(e, e, ac.gpi + ac.go)]))
            .none(move || Triples::new(&[]))
            .build()
    }

    /// Returns Newton-Raphson RHS companion current sources for the Ebers-Moll BJT (NPN/PNP).
    /// Uses Ieq = I(v) - G(v)*v for each nonlinear element.
    pub fn pairs(&self, x_vec: &[Numeric]) -> Pairs<Numeric, 3> {
        self.pairs_from(&self.evaluate(x_vec, UT))
    }

    /// Companion-current stamps for an evaluated bias point.
    fn pairs_from(&self, eval: &BjtEvaluation) -> Pairs<Numeric, 3> {
        let (v_be, v_bc) = (eval.v_be, eval.v_bc);
        let (i_be, i_bc) = (eval.i_be, eval.i_bc);
        let (g_be, g_bc) = (eval.g_be, eval.g_bc);
        let (i_le_be, i_le_bc) = (eval.i_le_be, eval.i_le_bc);
        let (g_le_be, g_le_bc) = (eval.g_le_be, eval.g_le_bc);

        // Full Ebers-Moll with forward and reverse beta
        let beta = self.value.beta;
        let br = self.value.br;
        let i_ct = beta * i_be; // Forward transport current
        let i_et = br * i_bc; // Reverse transport current
        let g_m = beta * g_be;
        let g_mr = br * g_bc;

        // NR equivalent currents: Ieq = I - G*V (transport + leakage)
        let ieq_be = Numeric::mul_add(g_be, -v_be, i_be);
        let ieq_bc = Numeric::mul_add(g_bc, -v_bc, i_bc);
        let ieq_ct = g_m.mul_add(-v_be, i_ct);
        let ieq_et = g_mr.mul_add(-v_bc, i_et);
        // Leakage NR currents
        let ieq_le_be = Numeric::mul_add(g_le_be, -v_be, i_le_be);
        let ieq_le_bc = Numeric::mul_add(g_le_bc, -v_bc, i_le_bc);

        // Terminal currents (into device nodes) with reverse beta and leakage:
        // Ib = Icc/beta + Iec/br + I_le_be + I_le_bc
        let b_be = -ieq_be;
        let b_bc = -ieq_bc;
        let b_ct = -ieq_ct;
        let b_et = -ieq_et;
        let b_le_be = -ieq_le_be;
        let b_le_bc = -ieq_le_bc;

        // Extract terminal currents for cleaner code
        let i_base = b_be + b_bc + b_le_be + b_le_bc;
        let i_collector = -b_bc - b_ct - b_et - b_le_bc;
        let i_emitter = -b_be + b_ct + b_et + b_le_be;

        match_three_terminal(self.b_idx(), self.c_idx(), self.e_idx())
            .all(move |b, c, e| {
                // Ebers-Moll KCL with leakage: Ib = Icc/beta + Iec/br + I_le_be + I_le_bc
                Pairs::new(&[(b, i_base), (c, i_collector), (e, i_emitter)])
            })
            .first_second(move |b, c| Pairs::new(&[(b, i_base), (c, i_collector)]))
            .first_third(move |b, e| Pairs::new(&[(b, b_be + b_le_be), (e, -b_be - b_le_be)]))
            .second_third(move |c, e| {
                Pairs::new(&[(c, -b_ct - b_et - b_le_bc), (e, b_ct + b_et + b_le_be)])
            })
            .first_only(move |b| Pairs::new(&[(b, Numeric::zero())]))
            .second_only(move |c| Pairs::new(&[(c, Numeric::zero())]))
            .third_only(move |e| Pairs::new(&[(e, Numeric::zero())]))
            .none(move || Pairs::new(&[]))
            .build()
    }

    pub fn b_idx(&self) -> Option<usize> {
        self.base.as_ref().map(|v| v.idx())
    }

    pub fn c_idx(&self) -> Option<usize> {
        self.collector.as_ref().map(|v| v.idx())
    }

    pub fn e_idx(&self) -> Option<usize> {
        self.emitter.as_ref().map(|v| v.idx())
    }

    /// Returns the indices for the triples representing matrix A.
    /// Used for building the Jacobian matrix.
    pub fn stamp_indices(&self) -> Option<StampIndices<12>> {
        let b_idx = self.b_idx();
        let c_idx = self.c_idx();
        let e_idx = self.e_idx();

        match (b_idx, c_idx, e_idx) {
            // All three terminals connected - full BJT model
            (Some(b), Some(c), Some(e)) => Some(StampIndices::new(&[
                (b, b),
                (e, e),
                (b, e),
                (e, b), // BE diode
                (b, b),
                (c, c),
                (b, c),
                (c, b), // BC diode
                (c, b),
                (b, c), // Transistor action
                (c, e),
                (e, c), // CE path
            ])),

            // Base and Collector connected, Emitter grounded
            (Some(b), Some(c), None) => Some(StampIndices::new(&[(b, b), (c, c), (b, c), (c, b)])),

            // Base and Emitter connected, Collector grounded
            (Some(b), None, Some(e)) => Some(StampIndices::new(&[(b, b), (e, e), (b, e), (e, b)])),

            // Collector and Emitter connected, Base grounded
            (None, Some(c), Some(e)) => Some(StampIndices::new(&[(c, c), (e, e)])),

            // Only one terminal connected
            (Some(b), None, None) => Some(StampIndices::new(&[(b, b)])),
            (None, Some(c), None) => Some(StampIndices::new(&[(c, c)])),
            (None, None, Some(e)) => Some(StampIndices::new(&[(e, e)])),

            // No terminals connected
            (None, None, None) => None,
        }
    }
}
