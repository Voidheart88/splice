//! Extended BJT model: Gummel-Poon with normalized base charge.
//!
//! `Bjt0Bundle` uses an Ebers-Moll transport core. This model adds the
//! Gummel-Poon normalized base charge `q_b`, so the Early effect and
//! high-injection roll-off act on the transport current itself:
//!
//! ```text
//! q1 = 1 / (1 - v_bc/VAF - v_be/VAR)
//! q2 = IS/IKF·(e^(v_be/NF·VT) - 1) + IS/IKR·(e^(v_bc/NR·VT) - 1)
//! qb = q1/2 · (1 + sqrt(1 + 4·q2))
//! Icc = IS/qb · (e^(v_be/NF·VT) - e^(v_bc/NR·VT))
//! Ib  = IS/BF·(e^(v_be/NF·VT) - 1) + ISE·(e^(v_be/NE·VT) - 1) + (b-c terms)
//! ```

pub mod help;
pub mod nonlinear;
pub mod reactive;
use super::super::*;
use super::BJTACParams;
use crate::models::spice_utils::limited_exp;
use crate::spot::*;
use std::sync::Arc;

use super::bjt0::TransistorType;
use crate::frontends::spice::{ModelParams, ModelType};
use std::collections::HashMap;

/// Options for the extended BJT (Gummel-Poon) model.
#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub struct Bjt1Options {
    /// NPN or PNP.
    pub transistor_type: TransistorType,
    /// IS - transport saturation current.
    pub is: Numeric,
    /// NF - forward emission coefficient.
    pub n: Numeric,
    /// BF - ideal forward beta.
    pub beta: Numeric,
    /// VAF - forward Early voltage (default infinite: no base-charge
    /// modulation, matching ngspice where VAF 0 means off).
    pub va: Numeric,
    /// BR - ideal reverse beta.
    pub br: Numeric,
    /// NR - reverse emission coefficient.
    pub nr: Numeric,
    /// VAR - reverse Early voltage (default infinite: no base-charge
    /// modulation, matching ngspice where VAR 0 means off).
    pub var: Numeric,
    /// IKF - forward knee current (high-injection roll-off).
    pub ikf: Option<Numeric>,
    /// IKR - reverse knee current.
    pub ikr: Option<Numeric>,
    /// ISE - B-E leakage saturation current.
    pub ise: Option<Numeric>,
    /// NE - B-E leakage emission coefficient.
    pub ne: Numeric,
    /// ISC - B-C leakage saturation current.
    pub isc: Option<Numeric>,
    /// NC - B-C leakage emission coefficient.
    pub nc: Numeric,
    /// RB - zero-bias base resistance (`None`/0 = no base resistance).
    pub rb: Option<Numeric>,
    /// IRB - base current where the base resistance falls to half of RB
    /// (`None` = RB constant, modulated by qb only).
    pub irb: Option<Numeric>,
    /// RBM - minimum base resistance at high current (defaults to RB).
    pub rbm: Option<Numeric>,
    /// RE - emitter series resistance (`None`/0 = none).
    pub re: Option<Numeric>,
    /// RC - collector series resistance (`None`/0 = none).
    pub rc: Option<Numeric>,
    /// RCO - intrinsic collector resistance (quasisaturation), Ohms.
    pub rco: Option<Numeric>,
    /// VO - epitaxial drift saturation voltage (quasisaturation), V.
    pub vo: Numeric,
    /// GAMMA - epitaxial doping factor (quasisaturation).
    pub gamma: Numeric,
    /// QCO - epitaxial charge coefficient (quasisaturation), C.
    pub qco: Numeric,
    /// CJE - B-E zero-bias depletion capacitance.
    pub cje: Option<Numeric>,
    /// CJC - B-C zero-bias depletion capacitance.
    pub cjc: Option<Numeric>,
    /// VJE - B-E junction potential.
    pub vje: Numeric,
    /// VJC - B-C junction potential.
    pub vjc: Numeric,
    /// MJE - B-E grading coefficient.
    pub mje: Numeric,
    /// MJC - B-C grading coefficient.
    pub mjc: Numeric,
    /// TF - forward transit time (the diffusion capacitance driver).
    pub tf: Option<Numeric>,
    /// TR - reverse transit time (the B-C diffusion capacitance driver).
    pub tr: Option<Numeric>,
    /// FC - forward-bias depletion capacitance coefficient.
    pub fc: Numeric,
    /// XCJC - fraction of CJC connected to the internal base.
    pub xcjc: Numeric,
    /// CJS - collector-substrate zero-bias depletion capacitance.
    pub cjs: Option<Numeric>,
    /// VJS - collector-substrate junction potential.
    pub vjs: Numeric,
    /// MJS - collector-substrate grading coefficient.
    pub mjs: Numeric,
    /// XTF - TF bias-dependence coefficient.
    pub xtf: Option<Numeric>,
    /// VTF - TF base-collector voltage dependence.
    pub vtf: Option<Numeric>,
    /// ITF - TF high-current dependence.
    pub itf: Option<Numeric>,
    /// PTF - excess phase at 1/(2*pi*TF) Hz.
    pub ptf: Option<Numeric>,
    /// EG - activation energy for temperature scaling.
    pub eg: Numeric,
    /// XTI - IS temperature exponent.
    pub xti: Numeric,
    /// XTB - beta/IS temperature exponent.
    pub xtb: Numeric,
    /// TNOM - nominal temperature (Kelvin).
    pub tnom: Numeric,
    /// KF - flicker noise coefficient.
    pub kf: Option<Numeric>,
    /// AF - flicker noise exponent.
    pub af: Option<Numeric>,
}

impl Default for Bjt1Options {
    fn default() -> Self {
        Self {
            transistor_type: TransistorType::default(),
            is: 1e-16,
            n: 1.0,
            beta: 100.0,
            va: Numeric::INFINITY,
            br: 1.0,
            nr: 1.0,
            var: Numeric::INFINITY,
            ikf: None,
            ikr: None,
            ise: None,
            ne: 1.5,
            isc: None,
            nc: 2.0,
            rb: None,
            irb: None,
            rbm: None,
            re: None,
            rc: None,
            rco: None,
            vo: 0.0,
            gamma: 0.0,
            qco: 0.0,
            cje: None,
            cjc: None,
            vje: 0.75,
            vjc: 0.75,
            mje: 0.33,
            mjc: 0.33,
            tf: None,
            tr: None,
            fc: 0.5,
            xcjc: 1.0,
            cjs: None,
            vjs: 0.75,
            mjs: 0.0,
            xtf: None,
            vtf: None,
            itf: None,
            ptf: None,
            eg: 1.11,
            xti: 3.0,
            xtb: 0.0,
            tnom: 300.15,
            kf: None,
            af: None,
        }
    }
}

/// Resolves model parameters from the registry (free function).
///
/// The established free-function pattern: the device store's setup path
/// calls it per device, the bundle's `resolve_model` delegates to it.
///
/// Copies the Gummel-Poon card parameters `Bjt1Options` models, including
/// series resistances and the reactive/temperature parameters supported by
/// the Bjt1 surface. Parameters outside the model's surface stay in the
/// registry bag unapplied (docs/todo.md, model parity).
pub fn bjt1_resolve_model(
    model_name: Option<&str>,
    model_registry: &HashMap<String, ModelParams>,
    options: &mut Bjt1Options,
) {
    if let Some(model_name) = model_name
        && let Some(model_params) = model_registry.get(model_name).or_else(|| {
            model_registry
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(model_name))
                .map(|(_, value)| value)
        })
    {
        // Set transistor type from model type
        if model_params.model_type == ModelType::Pnp {
            options.transistor_type = TransistorType::Pnp;
        } else {
            options.transistor_type = TransistorType::Npn;
        }

        if let Some(bf) = model_params.params.get("bf").copied() {
            options.beta = bf;
        }
        if let Some(br) = model_params.params.get("br").copied() {
            options.br = br;
        }
        if let Some(nf) = model_params.params.get("nf").copied() {
            options.n = nf;
        }
        if let Some(nr) = model_params.params.get("nr").copied() {
            options.nr = nr;
        }
        if let Some(is) = model_params.params.get("is").copied() {
            options.is = is;
        }
        if let Some(vaf) = model_params.params.get("vaf").copied() {
            options.va = vaf;
        }
        if let Some(var) = model_params.params.get("var").copied() {
            options.var = var;
        }
        if let Some(ikf) = model_params.params.get("ikf").copied() {
            options.ikf = Some(ikf);
        }
        if let Some(ikr) = model_params.params.get("ikr").copied() {
            options.ikr = Some(ikr);
        }
        if let Some(ise) = model_params.params.get("ise").copied() {
            options.ise = Some(ise);
        }
        if let Some(isc) = model_params.params.get("isc").copied() {
            options.isc = Some(isc);
        }
        if let Some(ne) = model_params.params.get("ne").copied() {
            options.ne = ne;
        }
        if let Some(nc) = model_params.params.get("nc").copied() {
            options.nc = nc;
        }
        if let Some(rb) = model_params.params.get("rb").copied() {
            options.rb = Some(rb);
        }
        if let Some(irb) = model_params.params.get("irb").copied() {
            options.irb = Some(irb);
        }
        if let Some(rbm) = model_params.params.get("rbm").copied() {
            options.rbm = Some(rbm);
        }
        if let Some(re) = model_params.params.get("re").copied() {
            options.re = Some(re);
        }
        if let Some(rc) = model_params.params.get("rc").copied() {
            options.rc = Some(rc);
        }
        if let Some(rco) = model_params.params.get("rco").copied() {
            options.rco = Some(rco);
        }
        if let Some(vo) = model_params.params.get("vo").copied() {
            options.vo = vo;
        }
        if let Some(gamma) = model_params.params.get("gamma").copied() {
            options.gamma = gamma;
        }
        if let Some(qco) = model_params.params.get("qco").copied() {
            options.qco = qco;
        }
        if let Some(kf) = model_params.params.get("kf").copied() {
            options.kf = Some(kf);
        }
        if let Some(af) = model_params.params.get("af").copied() {
            options.af = Some(af);
        }
        if let Some(cje) = model_params.params.get("cje").copied() {
            options.cje = Some(cje);
        }
        if let Some(cjc) = model_params.params.get("cjc").copied() {
            options.cjc = Some(cjc);
        }
        if let Some(vje) = model_params.params.get("vje").copied() {
            options.vje = vje;
        }
        if let Some(vjc) = model_params.params.get("vjc").copied() {
            options.vjc = vjc;
        }
        if let Some(mje) = model_params.params.get("mje").copied() {
            options.mje = mje;
        }
        if let Some(mjc) = model_params.params.get("mjc").copied() {
            options.mjc = mjc;
        }
        if let Some(tf) = model_params.params.get("tf").copied() {
            options.tf = Some(tf);
        }
        if let Some(tr) = model_params.params.get("tr").copied() {
            options.tr = Some(tr);
        }
        if let Some(fc) = model_params.params.get("fc").copied() {
            options.fc = fc;
        }
        if let Some(xcjc) = model_params.params.get("xcjc").copied() {
            options.xcjc = xcjc;
        }
        if let Some(cjs) = model_params.params.get("cjs").copied() {
            options.cjs = Some(cjs);
        }
        if let Some(vjs) = model_params.params.get("vjs").copied() {
            options.vjs = vjs;
        }
        if let Some(mjs) = model_params.params.get("mjs").copied() {
            options.mjs = mjs;
        }
        if let Some(xtf) = model_params.params.get("xtf").copied() {
            options.xtf = Some(xtf);
        }
        if let Some(vtf) = model_params.params.get("vtf").copied() {
            options.vtf = Some(vtf);
        }
        if let Some(itf) = model_params.params.get("itf").copied() {
            options.itf = Some(itf);
        }
        if let Some(ptf) = model_params.params.get("ptf").copied() {
            options.ptf = Some(ptf);
        }
        if let Some(eg) = model_params.params.get("eg").copied() {
            options.eg = eg;
        }
        if let Some(xti) = model_params.params.get("xti").copied() {
            options.xti = xti;
        }
        if let Some(xtb) = model_params.params.get("xtb").copied() {
            options.xtb = xtb;
        }
        if let Some(tnom) = model_params.params.get("tnom").copied() {
            options.tnom = tnom;
        }
    }
}

/// Gummel-Poon evaluation at one bias point (NPN-normalized).
///
/// All values refer to the normalized junction voltages `v_be` and `v_bc`;
/// PNP polarity is applied by the caller.
#[derive(Debug, Clone, Copy)]
struct GpEvaluation {
    /// Base current into the device.
    i_b: Numeric,
    /// Collector current into the device.
    i_c: Numeric,
    /// d(I_b)/d(v_be)
    d_ib_dvbe: Numeric,
    /// d(I_b)/d(v_bc)
    d_ib_dvbc: Numeric,
    /// d(I_c)/d(v_be)
    d_ic_dvbe: Numeric,
    /// d(I_c)/d(v_bc)
    d_ic_dvbc: Numeric,
    /// The normalized base charge qb (1 for GP-neutral options).
    qb: Numeric,
    /// d(IS/qb * e_be)/d(v_be) - forward transport conductance (TF diffusion).
    d_ife_dvbe: Numeric,
    /// d(IS/qb * e_bc)/d(v_bc) - reverse transport conductance (TR diffusion).
    d_ire_dvbc: Numeric,
    /// Forward transport current IF = IS/qb * (exp(v_be/(NF*VT)) - 1).
    i_f: Numeric,
}

/// A Gummel-Poon bipolar transistor.
#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub struct Bjt1Bundle {
    name: Arc<str>,
    base: Option<Variable>,
    collector: Option<Variable>,
    emitter: Option<Variable>,
    value: Bjt1Options,
    /// Model card name (`None` = bare instance); resolved once at setup.
    model_name: Option<Arc<str>>,
    ac_mode: Option<BJTACParams>,
}

impl Bjt1Bundle {
    /// Create a new `Bjt1Bundle`. `value` may be `None` to use defaults.
    pub fn new(
        name: Arc<str>,
        base: Option<Variable>,
        collector: Option<Variable>,
        emitter: Option<Variable>,
        value: Option<Bjt1Options>,
        model_name: Option<Arc<str>>,
    ) -> Self {
        Self {
            name,
            base,
            collector,
            emitter,
            value: value.unwrap_or_default(),
            model_name,
            ac_mode: None,
        }
    }

    /// The element name.
    pub fn name(&self) -> Arc<str> {
        self.name.clone()
    }

    /// The model card name, if any.
    pub const fn model_name(&self) -> Option<&Arc<str>> {
        self.model_name.as_ref()
    }

    /// Copies the model card's Gummel-Poon parameters into the options.
    pub fn resolve_model(&mut self, model_registry: &HashMap<String, ModelParams>) {
        bjt1_resolve_model(self.model_name.as_deref(), model_registry, &mut self.value);
    }

    /// The model options.
    pub const fn options(&self) -> &Bjt1Options {
        &self.value
    }

    /// The base terminal, if connected.
    pub const fn base(&self) -> Option<&Variable> {
        self.base.as_ref()
    }

    /// The collector terminal, if connected.
    pub const fn collector(&self) -> Option<&Variable> {
        self.collector.as_ref()
    }

    /// The emitter terminal, if connected.
    pub const fn emitter(&self) -> Option<&Variable> {
        self.emitter.as_ref()
    }

    /// Base node index.
    pub fn b_idx(&self) -> Option<usize> {
        self.base.as_ref().map(Variable::idx)
    }

    /// Collector node index.
    pub fn c_idx(&self) -> Option<usize> {
        self.collector.as_ref().map(Variable::idx)
    }

    /// Emitter node index.
    pub fn e_idx(&self) -> Option<usize> {
        self.emitter.as_ref().map(Variable::idx)
    }

    /// Physical terminal currents `[I_b, I_c, I_e]`, Jacobian
    /// `[[dI/dv_b, dI/dv_c, dI/dv_e]; 3]` and node voltages at `x_vec`.
    ///
    /// Missing nodes are treated as ground. For PNP the normalized model is
    /// evaluated at negated junction voltages, the currents are negated and
    /// the Jacobian is unchanged (the two sign flips cancel).
    ///
    /// Test seam: the Newton and store paths call the free
    /// `nonlinear::terminal_model` directly; the tests characterize the
    /// physics through this bundle method.
    #[cfg(test)]
    pub(super) fn terminal_model(
        &self,
        x_vec: &[Numeric],
        previous: &[Numeric],
        vt: Numeric,
    ) -> ([Numeric; 3], [[Numeric; 3]; 3], [Numeric; 3]) {
        nonlinear::terminal_model(
            &self.value,
            [self.b_idx(), self.c_idx(), self.e_idx()],
            x_vec,
            previous,
            vt,
        )
    }
}

/// Leakage diode current and conductance (zero without the parameter).
fn leakage(
    v: Numeric,
    saturation: Option<Numeric>,
    emission: Numeric,
    vt: Numeric,
) -> (Numeric, Numeric) {
    saturation.map_or_else(
        || (Numeric::zero(), Numeric::zero()),
        |is_leak| {
            let exp_v = limited_exp(v / (emission * vt));
            let current = is_leak * (exp_v - Numeric::one());
            let conductance = is_leak * exp_v / (emission * vt);
            (current, conductance)
        },
    )
}

/// Applies ngspice BJT temperature scaling (TLEV=0, TLEVC=0) to `Bjt1Options`.
///
/// Follows `bjttemp.c`: IS/ISE/ISC/BF/BR and junction V/C are scaled from
/// TNOM to `temp` (Kelvin). Parameters without temp coefficients in this
/// model surface (TF/TR/RE/RC/RB/...) remain unchanged.
pub fn bjt1_apply_temperature(options: &mut Bjt1Options, temp: Numeric) {
    use crate::spot::{ELE_CHRG, KB};
    let tnom = options.tnom;
    let vt = temp * KB / ELE_CHRG;
    let vtnom = tnom * KB / ELE_CHRG;
    let ratio1 = temp / tnom - 1.0;
    let ratlog = (temp / tnom).ln();
    let fact1 = tnom / 300.15;
    let fact2 = temp / 300.15;

    let factlog = options.xti.mul_add(ratlog, ratio1 * options.eg / vt);
    let factor = factlog.exp();
    let bfactor = (ratlog * options.xtb).exp();

    let leak_be = spice2_leak(options.ise, options.is);
    let leak_bc = spice2_leak(options.isc, options.is);
    options.is *= factor;
    let ise_t = leak_be * (factlog / options.ne).exp() / bfactor;
    let isc_t = leak_bc * (factlog / options.nc).exp() / bfactor;
    options.ise = scaled_leak(options.ise, ise_t);
    options.isc = scaled_leak(options.isc, isc_t);
    options.beta *= bfactor;
    options.br *= bfactor;

    let pb = junction_pb_factors(vt, vtnom, fact1, fact2, temp, tnom);
    let (vje_t, cje_t) =
        junction_temp_tlevc0(options.vje, options.cje.unwrap_or(0.0), options.mje, &pb);
    options.vje = vje_t;
    if options.cje.is_some() {
        options.cje = Some(cje_t);
    }
    let (vjc_t, cjc_t) =
        junction_temp_tlevc0(options.vjc, options.cjc.unwrap_or(0.0), options.mjc, &pb);
    options.vjc = vjc_t;
    if options.cjc.is_some() {
        options.cjc = Some(cjc_t);
    }
    let (vjs_t, cjs_t) =
        junction_temp_tlevc0(options.vjs, options.cjs.unwrap_or(0.0), options.mjs, &pb);
    options.vjs = vjs_t;
    if options.cjs.is_some() {
        options.cjs = Some(cjs_t);
    }
}

fn spice2_leak(leak: Option<Numeric>, is: Numeric) -> Numeric {
    match leak {
        Some(v) if v > 1e-4 => v * is,
        Some(v) => v,
        None => 0.0,
    }
}

fn scaled_leak(original: Option<Numeric>, scaled: Numeric) -> Option<Numeric> {
    if original.is_some() || scaled > 0.0 {
        Some(scaled)
    } else {
        None
    }
}

struct PbFactors {
    pbfact: Numeric,
    pbfact1: Numeric,
    fact1: Numeric,
    fact2: Numeric,
    temp: Numeric,
    tnom: Numeric,
}

fn junction_pb_factors(
    vt: Numeric,
    vtnom: Numeric,
    fact1: Numeric,
    fact2: Numeric,
    temp: Numeric,
    tnom: Numeric,
) -> PbFactors {
    use crate::spot::{ELE_CHRG, KB};
    const REFTEMP: Numeric = 300.15;
    let egfet = 1.16 - (7.02e-4 * temp * temp) / (temp + 1108.0);
    let arg = -egfet / (2.0 * KB * temp) + 1.1150877 / (2.0 * KB * REFTEMP);
    let pbfact = -2.0 * vt * ELE_CHRG.mul_add(arg, 1.5 * fact2.ln());
    let egfet1 = 1.16 - (7.02e-4 * tnom * tnom) / (tnom + 1108.0);
    let arg1 = -egfet1 / (2.0 * KB * tnom) + 1.1150877 / (2.0 * KB * REFTEMP);
    let pbfact1 = -2.0 * vtnom * ELE_CHRG.mul_add(arg1, 1.5 * fact1.ln());
    PbFactors {
        pbfact,
        pbfact1,
        fact1,
        fact2,
        temp,
        tnom,
    }
}

fn junction_temp_tlevc0(
    vj: Numeric,
    cj: Numeric,
    mj: Numeric,
    pb: &PbFactors,
) -> (Numeric, Numeric) {
    const REFTEMP: Numeric = 300.15;
    let pbo = (vj - pb.pbfact1) / pb.fact1;
    let gmaold = (vj - pbo) / pbo;
    let cj_t = cj / mj.mul_add(4e-4f64.mul_add(pb.tnom - REFTEMP, -gmaold), 1.0);
    let vj_t = pbo.mul_add(pb.fact2, pb.pbfact);
    let gmanew = (vj_t - pbo) / pbo;
    let cj_t = cj_t * mj.mul_add(4e-4f64.mul_add(pb.temp - REFTEMP, -gmanew), 1.0);
    (vj_t, cj_t)
}

#[cfg(test)]
mod tests;
