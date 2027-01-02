use super::{
    BjtModelParams, DiodeModelParams, JfetModelParams, Mos0ModelParams, SwitchModelParams,
};
use crate::spot::Numeric;

pub(super) fn diode_get(p: &DiodeModelParams, name: &str) -> Option<Numeric> {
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
pub(super) fn diode_set(p: &mut DiodeModelParams, name: &str, v: Numeric) -> bool {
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
pub(super) fn diode_pairs(p: &DiodeModelParams) -> Vec<(String, Numeric)> {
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
pub(super) fn bjt_get(p: &BjtModelParams, name: &str) -> Option<Numeric> {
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
pub(super) fn bjt_set(p: &mut BjtModelParams, name: &str, v: Numeric) -> bool {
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
pub(super) fn bjt_pairs(p: &BjtModelParams) -> Vec<(String, Numeric)> {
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
pub(super) fn mos0_get(p: &Mos0ModelParams, name: &str) -> Option<Numeric> {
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
pub(super) fn mos0_set(p: &mut Mos0ModelParams, name: &str, v: Numeric) -> bool {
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
pub(super) fn mos0_pairs(p: &Mos0ModelParams) -> Vec<(String, Numeric)> {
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
pub(super) fn jfet_get(p: &JfetModelParams, name: &str) -> Option<Numeric> {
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
pub(super) fn jfet_set(p: &mut JfetModelParams, name: &str, v: Numeric) -> bool {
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
pub(super) fn jfet_pairs(p: &JfetModelParams) -> Vec<(String, Numeric)> {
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
pub(super) fn switch_get(p: &SwitchModelParams, name: &str) -> Option<Numeric> {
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
pub(super) fn switch_set(p: &mut SwitchModelParams, name: &str, v: Numeric) -> bool {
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
pub(super) fn switch_pairs(p: &SwitchModelParams) -> Vec<(String, Numeric)> {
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
