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

mod maps;
use maps::{
    bjt_get, bjt_pairs, bjt_set, diode_get, diode_pairs, diode_set, jfet_get, jfet_pairs, jfet_set,
    mos0_get, mos0_pairs, mos0_set, switch_get, switch_pairs, switch_set,
};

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

mod schemas;
pub use schemas::{BjtModelParams, JfetModelParams, Mos0ModelParams, SwitchModelParams};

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
