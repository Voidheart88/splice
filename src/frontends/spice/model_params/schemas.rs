use crate::spot::Numeric;

/// Canonical typed diode model parameters.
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
