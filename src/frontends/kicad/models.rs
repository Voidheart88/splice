use super::*;
use crate::models::mosfet::ChannelType;
use crate::models::mosfet::Mos0Options;
use crate::models::spice_utils::parse_spice_value;
use crate::spot::TEMP_NOMINAL;

impl KicadFrontend {
    pub(crate) fn parse_value(value: &str) -> Result<Numeric, FrontendError> {
        let value = value.trim();
        parse_spice_value(value)
            .ok_or_else(|| FrontendError::ParseError(format!("Invalid value: {value}")))
    }

    /// Parse BJT model parameters from value string
    /// Supports: "Q2N2222" (model name) or "beta=100,is=1e-14,n=1" (parameters)
    pub(super) fn parse_bjt_model(value: &str) -> Bjt0Options {
        let Some(params) = Self::parse_model_params(value) else {
            return Bjt0Options::default();
        };

        Bjt0Options {
            transistor_type: if Self::param_or(&params, &["type"], 0.0) == 1.0 {
                TransistorType::Pnp
            } else {
                TransistorType::default()
            },
            is: Self::param_or(&params, &["is"], Bjt0Options::default().is),
            n: Self::param_or(&params, &["n", "nf"], 1.0),
            beta: Self::param_or(&params, &["beta", "bf"], 100.0),
            early_voltage: Self::param_or(&params, &["va", "vaf"], 100.0),
            br: Self::param_or(&params, &["br"], 1.0),
            nr: Self::param_or(&params, &["nr"], 1.0),
            var: Self::param_or(&params, &["var"], 100.0),
            ikf: Self::param_or_opt(&params, &["ikf"]),
            ikr: Self::param_or_opt(&params, &["ikr"]),
            rb: Self::param_or_opt(&params, &["rb"]),
            re: Self::param_or_opt(&params, &["re"]),
            rc: Self::param_or_opt(&params, &["rc"]),
            ise: Self::param_or_opt(&params, &["ise"]),
            isc: Self::param_or_opt(&params, &["isc"]),
            ne: Self::param_or(&params, &["ne"], 1.5),
            nc: Self::param_or(&params, &["nc"], 2.0),
            cje: Self::param_or_opt(&params, &["cje"]),
            cjc: Self::param_or_opt(&params, &["cjc"]),
            vje: Self::param_or(&params, &["vje"], 0.75),
            vjc: Self::param_or(&params, &["vjc"], 0.75),
            mje: Self::param_or(&params, &["mje"], 0.33),
            mjc: Self::param_or(&params, &["mjc"], 0.33),
            tf: Self::param_or_opt(&params, &["tf"]),
            tr: Self::param_or_opt(&params, &["tr"]),
            // P2 parameters
            xti: Self::param_or(&params, &["xti"], 3.0),
            eg: Self::param_or(&params, &["eg"], 1.11),
            tnom: Self::param_or(&params, &["tnom"], TEMP_NOMINAL),
            xtf: Self::param_or_opt(&params, &["xtf"]),
            vtf: Self::param_or_opt(&params, &["vtf"]),
            itf: Self::param_or_opt(&params, &["itf"]),
            ptf: Self::param_or_opt(&params, &["ptf"]),
            kf: Self::param_or_opt(&params, &["kf"]),
            af: Self::param_or_opt(&params, &["af"]),
            cjs: Self::param_or_opt(&params, &["cjs"]),
            mjs: Self::param_or(&params, &["mjs"], 0.5),
            vjs: Self::param_or(&params, &["vjs"], 0.75),
        }
    }

    /// Parse MOSFET model parameters from value string
    /// Supports: "IRF540" (model name) or "kp=118e-6,vt0=0.43" (parameters)
    pub(super) fn parse_mosfet_model(value: &str) -> Mos0Options {
        let Some(params) = Self::parse_model_params(value) else {
            return Mos0Options::default();
        };

        Mos0Options {
            // Channel type (determined from VTO sign or explicit parameter)
            channel: if Self::param_or(&params, &["channel", "type"], 0.0) == 1.0 {
                ChannelType::PChannel
            } else {
                ChannelType::default()
            },
            // P0 parameters
            vt0: Self::param_or(&params, &["vt0", "vto", "vt"], 0.43),
            kp: Self::param_or(&params, &["kp"], 118e-6),
            lambda: Self::param_or_opt(&params, &["lambda"]),
            level: Self::param_or(&params, &["level"], 1.0),
            length: Self::param_or(&params, &["l", "length"], 100e-6),
            width: Self::param_or(&params, &["w", "width"], 100e-6),
            // P1: Body effect and capacitances
            gamma: Self::param_or_opt(&params, &["gamma"]),
            phi: Self::param_or(&params, &["phi"], 0.7),
            tox: Self::param_or_opt(&params, &["tox"]),
            cgso: Self::param_or_opt(&params, &["cgso"]),
            cgdo: Self::param_or_opt(&params, &["cgdo"]),
            cgbo: Self::param_or_opt(&params, &["cgbo"]),
            cbd: Self::param_or_opt(&params, &["cbd"]),
            cbs: Self::param_or_opt(&params, &["cbs"]),
            pb: Self::param_or(&params, &["pb"], 0.8),
            mj: Self::param_or(&params, &["mj"], 0.5),
            is: Self::param_or_opt(&params, &["is"]),
            // P1: Process parameters
            nsub: Self::param_or_opt(&params, &["nsub"]),
            uo: Self::param_or_opt(&params, &["uo"]),
            ld: Self::param_or_opt(&params, &["ld"]),
            // P2: Short-channel effects
            theta: Self::param_or_opt(&params, &["theta"]),
            delta: Self::param_or_opt(&params, &["delta"]),
            rds: Self::param_or_opt(&params, &["rds"]),
            // P2: Temperature
            xti: Self::param_or(&params, &["xti"], 3.0),
            eg: Self::param_or(&params, &["eg"], 1.11),
            tnom: Self::param_or(&params, &["tnom"], TEMP_NOMINAL),
            // Noise
            kf: Self::param_or_opt(&params, &["kf"]),
            af: Self::param_or_opt(&params, &["af"]),
        }
    }

    /// Parse a `key=value` model parameter, or `None` when the format is invalid.
    pub(super) fn parse_param(part: &str) -> Option<(String, Numeric)> {
        let parts: Vec<_> = part.split('=').collect();
        if parts.len() != 2 {
            return None;
        }
        let key = parts[0].trim().to_lowercase();
        let val = parts[1].trim().parse::<Numeric>().ok()?;
        Some((key, val))
    }

    /// Parse all comma-separated model parameters, or `None` when the value is
    /// a bare model name rather than a parameter list.
    pub(super) fn parse_model_params(value: &str) -> Option<Vec<(String, Numeric)>> {
        if !value.contains('=') {
            return None;
        }
        Some(value.split(',').filter_map(Self::parse_param).collect())
    }

    /// Look up the first parameter matching any of `names`, falling back to
    /// `default`.
    pub(super) fn param_or(
        params: &[(String, Numeric)],
        names: &[&str],
        default: Numeric,
    ) -> Numeric {
        params
            .iter()
            .find(|(k, _)| names.contains(&k.as_str()))
            .map(|(_, v)| *v)
            .unwrap_or(default)
    }

    /// Look up the first parameter matching any of `names`, returning None if not found.
    pub(super) fn param_or_opt(params: &[(String, Numeric)], names: &[&str]) -> Option<Numeric> {
        params
            .iter()
            .find(|(k, _)| names.contains(&k.as_str()))
            .map(|(_, v)| *v)
    }
}
