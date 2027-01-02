use crate::spot::Numeric;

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

pub(in crate::frontends::spice::model_params) fn mos0_get(
    p: &Mos0ModelParams,
    name: &str,
) -> Option<Numeric> {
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
pub(in crate::frontends::spice::model_params) fn mos0_set(
    p: &mut Mos0ModelParams,
    name: &str,
    v: Numeric,
) -> bool {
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
pub(in crate::frontends::spice::model_params) fn mos0_pairs(
    p: &Mos0ModelParams,
) -> Vec<(String, Numeric)> {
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
