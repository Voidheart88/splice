use std::collections::HashMap;

use crate::spot::Numeric;

use super::ModelType;

/// Typed diode model parameters extracted from a `.model D ...` directive.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DiodeModelParams {
    pub is: Option<Numeric>,
    pub n: Option<Numeric>,
    pub bv: Option<Numeric>,
    pub ibv: Option<Numeric>,
    pub cjo: Option<Numeric>,
    pub vj: Option<Numeric>,
    pub m: Option<Numeric>,
    pub tt: Option<Numeric>,
    pub eg: Option<Numeric>,
    pub xti: Option<Numeric>,
    pub rs: Option<Numeric>,
    pub ikf: Option<Numeric>,
    pub isr: Option<Numeric>,
    pub nr: Option<Numeric>,
    pub kf: Option<Numeric>,
    pub af: Option<Numeric>,
    /// Nominal temperature in Celsius (SPICE `TNOM`).
    pub tnom_celsius: Option<Numeric>,
}

/// Model parameters from a `.model` directive.
///
/// Canonical storage is typed per-device (`TypedKindParams`); a small compat
/// map is kept only for keys not represented by the typed schema.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelParams {
    /// The device family named by the directive (`D`, `NPN`, `NMOS`, ...).
    pub model_type: ModelType,
    typed: TypedKindParams,
    /// Unknown/extra keys not represented by typed per-device params.
    extras: HashMap<String, Numeric>,
}

#[derive(Debug, Clone, PartialEq)]
enum TypedKindParams {
    Diode(DiodeModelParams),
    Bjt(Box<BjtModelParams>),
    Mos0(Mos0ModelParams),
    Jfet(JfetModelParams),
    Switch(SwitchModelParams),
}

fn diode_get(p: &DiodeModelParams, name: &str) -> Option<Numeric> {
    match name {
        "is" => p.is,
        "n" => p.n,
        "bv" => p.bv,
        "ibv" => p.ibv,
        "rs" => p.rs,
        "cjo" => p.cjo,
        "vj" => p.vj,
        "m" => p.m,
        "tt" => p.tt,
        "eg" => p.eg,
        "xti" => p.xti,
        "ikf" => p.ikf,
        "isr" => p.isr,
        "nr" => p.nr,
        "kf" => p.kf,
        "af" => p.af,
        "tnom" => p.tnom_celsius,
        _ => None,
    }
}
fn diode_set(p: &mut DiodeModelParams, name: &str, v: Numeric) -> bool {
    match name {
        "is" => {
            p.is = Some(v);
            true
        }
        "n" => {
            p.n = Some(v);
            true
        }
        "bv" => {
            p.bv = Some(v);
            true
        }
        "ibv" => {
            p.ibv = Some(v);
            true
        }
        "rs" => {
            p.rs = Some(v);
            true
        }
        "cjo" => {
            p.cjo = Some(v);
            true
        }
        "vj" => {
            p.vj = Some(v);
            true
        }
        "m" => {
            p.m = Some(v);
            true
        }
        "tt" => {
            p.tt = Some(v);
            true
        }
        "eg" => {
            p.eg = Some(v);
            true
        }
        "xti" => {
            p.xti = Some(v);
            true
        }
        "ikf" => {
            p.ikf = Some(v);
            true
        }
        "isr" => {
            p.isr = Some(v);
            true
        }
        "nr" => {
            p.nr = Some(v);
            true
        }
        "kf" => {
            p.kf = Some(v);
            true
        }
        "af" => {
            p.af = Some(v);
            true
        }
        "tnom" => {
            p.tnom_celsius = Some(v);
            true
        }
        _ => false,
    }
}
fn diode_pairs(p: &DiodeModelParams) -> Vec<(String, Numeric)> {
    [
        ("is", p.is),
        ("n", p.n),
        ("bv", p.bv),
        ("ibv", p.ibv),
        ("rs", p.rs),
        ("cjo", p.cjo),
        ("vj", p.vj),
        ("m", p.m),
        ("tt", p.tt),
        ("eg", p.eg),
        ("xti", p.xti),
        ("ikf", p.ikf),
        ("isr", p.isr),
        ("nr", p.nr),
        ("kf", p.kf),
        ("af", p.af),
        ("tnom", p.tnom_celsius),
    ]
    .into_iter()
    .filter_map(|(k, v)| v.map(|v| (k.to_string(), v)))
    .collect()
}
fn bjt_get(p: &BjtModelParams, name: &str) -> Option<Numeric> {
    match name {
        "bf" => p.bf,
        "br" => p.br,
        "nf" => p.nf,
        "nr" => p.nr,
        "is" => p.is,
        "vaf" => p.vaf,
        "var" => p.var,
        "ikf" => p.ikf,
        "ikr" => p.ikr,
        "ise" => p.ise,
        "isc" => p.isc,
        "ne" => p.ne,
        "nc" => p.nc,
        "rb" => p.rb,
        "irb" => p.irb,
        "rbm" => p.rbm,
        "re" => p.re,
        "rc" => p.rc,
        "rco" => p.rco,
        "vo" => p.vo,
        "gamma" => p.gamma,
        "qco" => p.qco,
        "cje" => p.cje,
        "vje" => p.vje,
        "mje" => p.mje,
        "cjc" => p.cjc,
        "vjc" => p.vjc,
        "mjc" => p.mjc,
        "tf" => p.tf,
        "tr" => p.tr,
        "fc" => p.fc,
        "xcjc" => p.xcjc,
        "cjs" => p.cjs,
        "vjs" => p.vjs,
        "mjs" => p.mjs,
        "xtf" => p.xtf,
        "vtf" => p.vtf,
        "itf" => p.itf,
        "kf" => p.kf,
        "af" => p.af,
        _ => None,
    }
}
fn bjt_set(p: &mut BjtModelParams, name: &str, v: Numeric) -> bool {
    match name {
        "bf" => {
            p.bf = Some(v);
            true
        }
        "br" => {
            p.br = Some(v);
            true
        }
        "nf" => {
            p.nf = Some(v);
            true
        }
        "nr" => {
            p.nr = Some(v);
            true
        }
        "is" => {
            p.is = Some(v);
            true
        }
        "vaf" => {
            p.vaf = Some(v);
            true
        }
        "var" => {
            p.var = Some(v);
            true
        }
        "ikf" => {
            p.ikf = Some(v);
            true
        }
        "ikr" => {
            p.ikr = Some(v);
            true
        }
        "ise" => {
            p.ise = Some(v);
            true
        }
        "isc" => {
            p.isc = Some(v);
            true
        }
        "ne" => {
            p.ne = Some(v);
            true
        }
        "nc" => {
            p.nc = Some(v);
            true
        }
        "rb" => {
            p.rb = Some(v);
            true
        }
        "irb" => {
            p.irb = Some(v);
            true
        }
        "rbm" => {
            p.rbm = Some(v);
            true
        }
        "re" => {
            p.re = Some(v);
            true
        }
        "rc" => {
            p.rc = Some(v);
            true
        }
        "rco" => {
            p.rco = Some(v);
            true
        }
        "vo" => {
            p.vo = Some(v);
            true
        }
        "gamma" => {
            p.gamma = Some(v);
            true
        }
        "qco" => {
            p.qco = Some(v);
            true
        }
        "cje" => {
            p.cje = Some(v);
            true
        }
        "vje" => {
            p.vje = Some(v);
            true
        }
        "mje" => {
            p.mje = Some(v);
            true
        }
        "cjc" => {
            p.cjc = Some(v);
            true
        }
        "vjc" => {
            p.vjc = Some(v);
            true
        }
        "mjc" => {
            p.mjc = Some(v);
            true
        }
        "tf" => {
            p.tf = Some(v);
            true
        }
        "tr" => {
            p.tr = Some(v);
            true
        }
        "fc" => {
            p.fc = Some(v);
            true
        }
        "xcjc" => {
            p.xcjc = Some(v);
            true
        }
        "cjs" => {
            p.cjs = Some(v);
            true
        }
        "vjs" => {
            p.vjs = Some(v);
            true
        }
        "mjs" => {
            p.mjs = Some(v);
            true
        }
        "xtf" => {
            p.xtf = Some(v);
            true
        }
        "vtf" => {
            p.vtf = Some(v);
            true
        }
        "itf" => {
            p.itf = Some(v);
            true
        }
        "kf" => {
            p.kf = Some(v);
            true
        }
        "af" => {
            p.af = Some(v);
            true
        }
        _ => false,
    }
}
fn bjt_pairs(p: &BjtModelParams) -> Vec<(String, Numeric)> {
    [
        ("bf", p.bf),
        ("br", p.br),
        ("nf", p.nf),
        ("nr", p.nr),
        ("is", p.is),
        ("vaf", p.vaf),
        ("var", p.var),
        ("ikf", p.ikf),
        ("ikr", p.ikr),
        ("ise", p.ise),
        ("isc", p.isc),
        ("ne", p.ne),
        ("nc", p.nc),
        ("rb", p.rb),
        ("irb", p.irb),
        ("rbm", p.rbm),
        ("re", p.re),
        ("rc", p.rc),
        ("rco", p.rco),
        ("vo", p.vo),
        ("gamma", p.gamma),
        ("qco", p.qco),
        ("cje", p.cje),
        ("vje", p.vje),
        ("mje", p.mje),
        ("cjc", p.cjc),
        ("vjc", p.vjc),
        ("mjc", p.mjc),
        ("tf", p.tf),
        ("tr", p.tr),
        ("fc", p.fc),
        ("xcjc", p.xcjc),
        ("cjs", p.cjs),
        ("vjs", p.vjs),
        ("mjs", p.mjs),
        ("xtf", p.xtf),
        ("vtf", p.vtf),
        ("itf", p.itf),
        ("kf", p.kf),
        ("af", p.af),
    ]
    .into_iter()
    .filter_map(|(k, v)| v.map(|v| (k.to_string(), v)))
    .collect()
}
fn mos0_get(p: &Mos0ModelParams, name: &str) -> Option<Numeric> {
    match name {
        "vto" => p.vto,
        "kp" => p.kp,
        "lambda" => p.lambda,
        "phi" => p.phi,
        "gamma" => p.gamma,
        "w" => p.w,
        "l" => p.l,
        "tox" => p.tox,
        "nsub" => p.nsub,
        "uo" => p.uo,
        "level" => p.level,
        "theta" => p.theta,
        "delta" => p.delta,
        "ld" => p.ld,
        "rds" => p.rds,
        "cgso" => p.cgso,
        "cgdo" => p.cgdo,
        "cgbo" => p.cgbo,
        "cbd" => p.cbd,
        "cbs" => p.cbs,
        "pb" => p.pb,
        "mj" => p.mj,
        "is" => p.is,
        "kf" => p.kf,
        "af" => p.af,
        _ => None,
    }
}
fn mos0_set(p: &mut Mos0ModelParams, name: &str, v: Numeric) -> bool {
    match name {
        "vto" => {
            p.vto = Some(v);
            true
        }
        "kp" => {
            p.kp = Some(v);
            true
        }
        "lambda" => {
            p.lambda = Some(v);
            true
        }
        "phi" => {
            p.phi = Some(v);
            true
        }
        "gamma" => {
            p.gamma = Some(v);
            true
        }
        "w" => {
            p.w = Some(v);
            true
        }
        "l" => {
            p.l = Some(v);
            true
        }
        "tox" => {
            p.tox = Some(v);
            true
        }
        "nsub" => {
            p.nsub = Some(v);
            true
        }
        "uo" => {
            p.uo = Some(v);
            true
        }
        "level" => {
            p.level = Some(v);
            true
        }
        "theta" => {
            p.theta = Some(v);
            true
        }
        "delta" => {
            p.delta = Some(v);
            true
        }
        "ld" => {
            p.ld = Some(v);
            true
        }
        "rds" => {
            p.rds = Some(v);
            true
        }
        "cgso" => {
            p.cgso = Some(v);
            true
        }
        "cgdo" => {
            p.cgdo = Some(v);
            true
        }
        "cgbo" => {
            p.cgbo = Some(v);
            true
        }
        "cbd" => {
            p.cbd = Some(v);
            true
        }
        "cbs" => {
            p.cbs = Some(v);
            true
        }
        "pb" => {
            p.pb = Some(v);
            true
        }
        "mj" => {
            p.mj = Some(v);
            true
        }
        "is" => {
            p.is = Some(v);
            true
        }
        "kf" => {
            p.kf = Some(v);
            true
        }
        "af" => {
            p.af = Some(v);
            true
        }
        _ => false,
    }
}
fn mos0_pairs(p: &Mos0ModelParams) -> Vec<(String, Numeric)> {
    [
        ("vto", p.vto),
        ("kp", p.kp),
        ("lambda", p.lambda),
        ("phi", p.phi),
        ("gamma", p.gamma),
        ("w", p.w),
        ("l", p.l),
        ("tox", p.tox),
        ("nsub", p.nsub),
        ("uo", p.uo),
        ("level", p.level),
        ("theta", p.theta),
        ("delta", p.delta),
        ("ld", p.ld),
        ("rds", p.rds),
        ("cgso", p.cgso),
        ("cgdo", p.cgdo),
        ("cgbo", p.cgbo),
        ("cbd", p.cbd),
        ("cbs", p.cbs),
        ("pb", p.pb),
        ("mj", p.mj),
        ("is", p.is),
        ("kf", p.kf),
        ("af", p.af),
    ]
    .into_iter()
    .filter_map(|(k, v)| v.map(|v| (k.to_string(), v)))
    .collect()
}
fn jfet_get(p: &JfetModelParams, name: &str) -> Option<Numeric> {
    match name {
        "beta" => p.beta,
        "vto" => p.vto,
        "lambda" => p.lambda,
        "is" => p.is,
        "n" => p.n,
        "pb" => p.pb,
        "cgd" => p.cgd,
        "cgs" => p.cgs,
        "fc" => p.fc,
        "kf" => p.kf,
        "af" => p.af,
        _ => None,
    }
}
fn jfet_set(p: &mut JfetModelParams, name: &str, v: Numeric) -> bool {
    match name {
        "beta" => {
            p.beta = Some(v);
            true
        }
        "vto" => {
            p.vto = Some(v);
            true
        }
        "lambda" => {
            p.lambda = Some(v);
            true
        }
        "is" => {
            p.is = Some(v);
            true
        }
        "n" => {
            p.n = Some(v);
            true
        }
        "pb" => {
            p.pb = Some(v);
            true
        }
        "cgd" => {
            p.cgd = Some(v);
            true
        }
        "cgs" => {
            p.cgs = Some(v);
            true
        }
        "fc" => {
            p.fc = Some(v);
            true
        }
        "kf" => {
            p.kf = Some(v);
            true
        }
        "af" => {
            p.af = Some(v);
            true
        }
        _ => false,
    }
}
fn jfet_pairs(p: &JfetModelParams) -> Vec<(String, Numeric)> {
    [
        ("beta", p.beta),
        ("vto", p.vto),
        ("lambda", p.lambda),
        ("is", p.is),
        ("n", p.n),
        ("pb", p.pb),
        ("cgd", p.cgd),
        ("cgs", p.cgs),
        ("fc", p.fc),
        ("kf", p.kf),
        ("af", p.af),
    ]
    .into_iter()
    .filter_map(|(k, v)| v.map(|v| (k.to_string(), v)))
    .collect()
}
fn switch_get(p: &SwitchModelParams, name: &str) -> Option<Numeric> {
    match name {
        "ron" => p.ron,
        "roff" => p.roff,
        "von" => p.von,
        "voff" => p.voff,
        "vt" => p.vt,
        "vh" => p.vh,
        "ion" => p.ion,
        "ioff" => p.ioff,
        "it" => p.it,
        "ih" => p.ih,
        _ => None,
    }
}
fn switch_set(p: &mut SwitchModelParams, name: &str, v: Numeric) -> bool {
    match name {
        "ron" => {
            p.ron = Some(v);
            true
        }
        "roff" => {
            p.roff = Some(v);
            true
        }
        "von" => {
            p.von = Some(v);
            true
        }
        "voff" => {
            p.voff = Some(v);
            true
        }
        "vt" => {
            p.vt = Some(v);
            true
        }
        "vh" => {
            p.vh = Some(v);
            true
        }
        "ion" => {
            p.ion = Some(v);
            true
        }
        "ioff" => {
            p.ioff = Some(v);
            true
        }
        "it" => {
            p.it = Some(v);
            true
        }
        "ih" => {
            p.ih = Some(v);
            true
        }
        _ => false,
    }
}
fn switch_pairs(p: &SwitchModelParams) -> Vec<(String, Numeric)> {
    [
        ("ron", p.ron),
        ("roff", p.roff),
        ("von", p.von),
        ("voff", p.voff),
        ("vt", p.vt),
        ("vh", p.vh),
        ("ion", p.ion),
        ("ioff", p.ioff),
        ("it", p.it),
        ("ih", p.ih),
    ]
    .into_iter()
    .filter_map(|(k, v)| v.map(|v| (k.to_string(), v)))
    .collect()
}

impl TypedKindParams {
    fn for_type(model_type: &ModelType) -> Self {
        match model_type {
            ModelType::Diode => Self::Diode(DiodeModelParams::default()),
            ModelType::Npn | ModelType::Pnp => Self::Bjt(Box::default()),
            ModelType::Nmos | ModelType::Pmos => Self::Mos0(Mos0ModelParams::default()),
            ModelType::Nfet | ModelType::Pfet => Self::Jfet(JfetModelParams::default()),
            ModelType::Sw | ModelType::Csw => Self::Switch(SwitchModelParams::default()),
        }
    }

    fn get(&self, name: &str) -> Option<Numeric> {
        match self {
            Self::Diode(p) => diode_get(p, name),
            Self::Bjt(p) => bjt_get(p, name),
            Self::Mos0(p) => mos0_get(p, name),
            Self::Jfet(p) => jfet_get(p, name),
            Self::Switch(p) => switch_get(p, name),
        }
    }

    fn set(&mut self, name: &str, value: Numeric) -> bool {
        match self {
            Self::Diode(p) => diode_set(p, name, value),
            Self::Bjt(p) => bjt_set(p, name, value),
            Self::Mos0(p) => mos0_set(p, name, value),
            Self::Jfet(p) => jfet_set(p, name, value),
            Self::Switch(p) => switch_set(p, name, value),
        }
    }

    fn iter_pairs(&self) -> Vec<(String, Numeric)> {
        match self {
            Self::Diode(p) => diode_pairs(p),
            Self::Bjt(p) => bjt_pairs(p),
            Self::Mos0(p) => mos0_pairs(p),
            Self::Jfet(p) => jfet_pairs(p),
            Self::Switch(p) => switch_pairs(p),
        }
    }
}
impl ModelParams {
    pub fn new(model_type: ModelType) -> Self {
        let typed = TypedKindParams::for_type(&model_type);
        Self {
            model_type,
            typed,
            extras: HashMap::new(),
        }
    }

    pub fn from_map(model_type: ModelType, params: HashMap<String, Numeric>) -> Self {
        let mut out = Self::new(model_type);
        params.into_iter().for_each(|(k, v)| out.insert(k, v));
        out
    }

    pub fn get(&self, name: &str) -> Option<Numeric> {
        self.typed
            .get(name)
            .or_else(|| self.extras.get(name).copied())
    }

    pub fn insert(&mut self, name: String, value: Numeric) {
        let key = name.to_ascii_lowercase();
        if !self.typed.set(&key, value) {
            self.extras.insert(key, value);
        }
    }

    pub fn contains_key(&self, name: &str) -> bool {
        self.get(name).is_some()
    }

    pub fn iter(&self) -> impl Iterator<Item = (String, Numeric)> {
        let mut v = self.typed.iter_pairs();
        v.extend(self.extras.iter().map(|(k, val)| (k.clone(), *val)));
        v.into_iter()
    }
}

/// Typed switch model parameters (`.model ... SW/CSW`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SwitchModelParams {
    pub ron: Option<Numeric>,
    pub roff: Option<Numeric>,
    pub von: Option<Numeric>,
    pub voff: Option<Numeric>,
    pub vt: Option<Numeric>,
    pub vh: Option<Numeric>,
    pub ion: Option<Numeric>,
    pub ioff: Option<Numeric>,
    pub it: Option<Numeric>,
    pub ih: Option<Numeric>,
}

/// Typed JFET model parameters.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct JfetModelParams {
    pub beta: Option<Numeric>,
    pub vto: Option<Numeric>,
    pub lambda: Option<Numeric>,
    pub is: Option<Numeric>,
    pub n: Option<Numeric>,
    pub pb: Option<Numeric>,
    pub cgd: Option<Numeric>,
    pub cgs: Option<Numeric>,
    pub fc: Option<Numeric>,
    pub kf: Option<Numeric>,
    pub af: Option<Numeric>,
}

/// Typed MOSFET level-0 model parameters.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Mos0ModelParams {
    pub vto: Option<Numeric>,
    pub kp: Option<Numeric>,
    pub lambda: Option<Numeric>,
    pub level: Option<Numeric>,
    pub l: Option<Numeric>,
    pub w: Option<Numeric>,
    pub gamma: Option<Numeric>,
    pub phi: Option<Numeric>,
    pub theta: Option<Numeric>,
    pub delta: Option<Numeric>,
    pub tox: Option<Numeric>,
    pub nsub: Option<Numeric>,
    pub uo: Option<Numeric>,
    pub ld: Option<Numeric>,
    pub rds: Option<Numeric>,
    pub cgso: Option<Numeric>,
    pub cgdo: Option<Numeric>,
    pub cgbo: Option<Numeric>,
    pub cbd: Option<Numeric>,
    pub cbs: Option<Numeric>,
    pub pb: Option<Numeric>,
    pub mj: Option<Numeric>,
    pub is: Option<Numeric>,
    pub kf: Option<Numeric>,
    pub af: Option<Numeric>,
}

/// Typed BJT model parameters (union used by BJT0/BJT1 resolution).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BjtModelParams {
    pub bf: Option<Numeric>,
    pub br: Option<Numeric>,
    pub nf: Option<Numeric>,
    pub nr: Option<Numeric>,
    pub is: Option<Numeric>,
    pub vaf: Option<Numeric>,
    pub var: Option<Numeric>,
    pub ikf: Option<Numeric>,
    pub ikr: Option<Numeric>,
    pub ise: Option<Numeric>,
    pub isc: Option<Numeric>,
    pub ne: Option<Numeric>,
    pub nc: Option<Numeric>,
    pub rb: Option<Numeric>,
    pub irb: Option<Numeric>,
    pub rbm: Option<Numeric>,
    pub re: Option<Numeric>,
    pub rc: Option<Numeric>,
    pub rco: Option<Numeric>,
    pub vo: Option<Numeric>,
    pub gamma: Option<Numeric>,
    pub qco: Option<Numeric>,
    pub cje: Option<Numeric>,
    pub cjc: Option<Numeric>,
    pub vje: Option<Numeric>,
    pub vjc: Option<Numeric>,
    pub mje: Option<Numeric>,
    pub mjc: Option<Numeric>,
    pub tf: Option<Numeric>,
    pub tr: Option<Numeric>,
    pub fc: Option<Numeric>,
    pub xcjc: Option<Numeric>,
    pub cjs: Option<Numeric>,
    pub vjs: Option<Numeric>,
    pub mjs: Option<Numeric>,
    pub xtf: Option<Numeric>,
    pub vtf: Option<Numeric>,
    pub itf: Option<Numeric>,
    pub ptf: Option<Numeric>,
    pub eg: Option<Numeric>,
    pub xti: Option<Numeric>,
    pub xtb: Option<Numeric>,
    pub tnom: Option<Numeric>,
    pub kf: Option<Numeric>,
    pub af: Option<Numeric>,
}

impl ModelParams {
    /// Typed diode view over the parsed model parameters.
    #[must_use]
    pub fn diode(&self) -> DiodeModelParams {
        let get = |k: &str| self.get(k);
        DiodeModelParams {
            is: get("is"),
            n: get("n"),
            bv: get("bv"),
            ibv: get("ibv"),
            cjo: get("cjo"),
            vj: get("vj"),
            m: get("m"),
            tt: get("tt"),
            eg: get("eg"),
            xti: get("xti"),
            rs: get("rs"),
            ikf: get("ikf"),
            isr: get("isr"),
            nr: get("nr"),
            kf: get("kf"),
            af: get("af"),
            tnom_celsius: get("tnom"),
        }
    }

    /// Typed switch view over the parsed model parameters.
    #[must_use]
    pub fn switch(&self) -> SwitchModelParams {
        let get = |k: &str| self.get(k);
        SwitchModelParams {
            ron: get("ron"),
            roff: get("roff"),
            von: get("von"),
            voff: get("voff"),
            vt: get("vt"),
            vh: get("vh"),
            ion: get("ion"),
            ioff: get("ioff"),
            it: get("it"),
            ih: get("ih"),
        }
    }

    /// Typed JFET view over the parsed model parameters.
    #[must_use]
    pub fn jfet(&self) -> JfetModelParams {
        let get = |k: &str| self.get(k);
        JfetModelParams {
            beta: get("beta"),
            vto: get("vto"),
            lambda: get("lambda"),
            is: get("is"),
            n: get("n"),
            pb: get("pb"),
            cgd: get("cgd"),
            cgs: get("cgs"),
            fc: get("fc"),
            kf: get("kf"),
            af: get("af"),
        }
    }

    /// Typed MOSFET level-0 view over the parsed model parameters.
    #[must_use]
    pub fn mos0(&self) -> Mos0ModelParams {
        let get = |k: &str| self.get(k);
        Mos0ModelParams {
            vto: get("vto"),
            kp: get("kp"),
            lambda: get("lambda"),
            level: get("level"),
            l: get("l"),
            w: get("w"),
            gamma: get("gamma"),
            phi: get("phi"),
            theta: get("theta"),
            delta: get("delta"),
            tox: get("tox"),
            nsub: get("nsub"),
            uo: get("uo"),
            ld: get("ld"),
            rds: get("rds"),
            cgso: get("cgso"),
            cgdo: get("cgdo"),
            cgbo: get("cgbo"),
            cbd: get("cbd"),
            cbs: get("cbs"),
            pb: get("pb"),
            mj: get("mj"),
            is: get("is"),
            kf: get("kf"),
            af: get("af"),
        }
    }

    /// Typed BJT view over the parsed model parameters.
    #[must_use]
    pub fn bjt(&self) -> BjtModelParams {
        let get = |k: &str| self.get(k);
        BjtModelParams {
            bf: get("bf"),
            br: get("br"),
            nf: get("nf"),
            nr: get("nr"),
            is: get("is"),
            vaf: get("vaf"),
            var: get("var"),
            ikf: get("ikf"),
            ikr: get("ikr"),
            ise: get("ise"),
            isc: get("isc"),
            ne: get("ne"),
            nc: get("nc"),
            rb: get("rb"),
            irb: get("irb"),
            rbm: get("rbm"),
            re: get("re"),
            rc: get("rc"),
            rco: get("rco"),
            vo: get("vo"),
            gamma: get("gamma"),
            qco: get("qco"),
            cje: get("cje"),
            cjc: get("cjc"),
            vje: get("vje"),
            vjc: get("vjc"),
            mje: get("mje"),
            mjc: get("mjc"),
            tf: get("tf"),
            tr: get("tr"),
            fc: get("fc"),
            xcjc: get("xcjc"),
            cjs: get("cjs"),
            vjs: get("vjs"),
            mjs: get("mjs"),
            xtf: get("xtf"),
            vtf: get("vtf"),
            itf: get("itf"),
            ptf: get("ptf"),
            eg: get("eg"),
            xti: get("xti"),
            xtb: get("xtb"),
            tnom: get("tnom"),
            kf: get("kf"),
            af: get("af"),
        }
    }
}
