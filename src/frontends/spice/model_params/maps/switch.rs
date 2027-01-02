use crate::spot::Numeric;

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

pub(in crate::frontends::spice::model_params) fn switch_get(
    p: &SwitchModelParams,
    name: &str,
) -> Option<Numeric> {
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
pub(in crate::frontends::spice::model_params) fn switch_set(
    p: &mut SwitchModelParams,
    name: &str,
    v: Numeric,
) -> bool {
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
pub(in crate::frontends::spice::model_params) fn switch_pairs(
    p: &SwitchModelParams,
) -> Vec<(String, Numeric)> {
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
