use crate::spot::Numeric;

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

pub(in crate::frontends::spice::model_params) fn bjt_get(
    p: &BjtModelParams,
    name: &str,
) -> Option<Numeric> {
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
pub(in crate::frontends::spice::model_params) fn bjt_set(
    p: &mut BjtModelParams,
    name: &str,
    v: Numeric,
) -> bool {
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
pub(in crate::frontends::spice::model_params) fn bjt_pairs(
    p: &BjtModelParams,
) -> Vec<(String, Numeric)> {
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
