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

pub(in crate::frontends::spice::model_params) fn diode_get(
    p: &DiodeModelParams,
    name: &str,
) -> Option<Numeric> {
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
pub(in crate::frontends::spice::model_params) fn diode_set(
    p: &mut DiodeModelParams,
    name: &str,
    v: Numeric,
) -> bool {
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
pub(in crate::frontends::spice::model_params) fn diode_pairs(
    p: &DiodeModelParams,
) -> Vec<(String, Numeric)> {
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
