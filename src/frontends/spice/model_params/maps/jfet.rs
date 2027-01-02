use super::super::JfetModelParams;
use crate::spot::Numeric;

pub(in crate::frontends::spice::model_params) fn jfet_get(
    p: &JfetModelParams,
    name: &str,
) -> Option<Numeric> {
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
pub(in crate::frontends::spice::model_params) fn jfet_set(
    p: &mut JfetModelParams,
    name: &str,
    v: Numeric,
) -> bool {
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
pub(in crate::frontends::spice::model_params) fn jfet_pairs(
    p: &JfetModelParams,
) -> Vec<(String, Numeric)> {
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
