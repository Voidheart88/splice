/// The BJT - yaml parsing module
use std::collections::HashMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::frontends::{get_variable, serde::ProcessSerdeElement};
use crate::models::Variable;
use crate::models::{Bjt0Bundle, Bjt1Bundle, Element, Unit};
use crate::spot::Numeric;

/// `BJT0Options` for serialization
#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct Bjt0OptionsSerde {
    pub is: Numeric,
    pub n: Numeric,
    pub beta: Numeric,
    pub early_voltage: Numeric,
}

/// `BJT1Options` for serialization
#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct Bjt1OptionsSerde {
    pub is: Numeric,
    pub n: Numeric,
    pub beta: Numeric,
    pub va: Numeric,
    /// CJE - B-E zero-bias depletion capacitance.
    #[serde(default)]
    pub cje: Option<Numeric>,
    /// CJC - B-C zero-bias depletion capacitance.
    #[serde(default)]
    pub cjc: Option<Numeric>,
    /// TF - forward transit time (the diffusion capacitance driver).
    #[serde(default)]
    pub tf: Option<Numeric>,
    /// TR - reverse transit time (the B-C diffusion capacitance driver).
    #[serde(default)]
    pub tr: Option<Numeric>,
    /// FC - forward-bias depletion capacitance coefficient.
    #[serde(default = "default_fc")]
    pub fc: Numeric,
    /// XCJC - fraction of CJC connected to the internal base.
    #[serde(default = "default_xcjc")]
    pub xcjc: Numeric,
    /// CJS - collector-substrate zero-bias depletion capacitance.
    #[serde(default)]
    pub cjs: Option<Numeric>,
    /// VJS - collector-substrate junction potential.
    #[serde(default = "default_vjs")]
    pub vjs: Numeric,
    /// MJS - collector-substrate grading coefficient.
    #[serde(default)]
    pub mjs: Numeric,
    /// XTF - TF bias-dependence coefficient.
    #[serde(default)]
    pub xtf: Option<Numeric>,
    /// VTF - TF base-collector voltage dependence.
    #[serde(default)]
    pub vtf: Option<Numeric>,
    /// ITF - TF high-current dependence.
    #[serde(default)]
    pub itf: Option<Numeric>,
    /// PTF - excess phase.
    #[serde(default)]
    pub ptf: Option<Numeric>,
    /// EG - activation energy.
    #[serde(default = "default_eg")]
    pub eg: Numeric,
    /// XTI - IS temperature exponent.
    #[serde(default = "default_xti")]
    pub xti: Numeric,
    /// XTB - beta/IS temperature exponent.
    #[serde(default)]
    pub xtb: Numeric,
    /// TNOM - nominal temperature (Kelvin).
    #[serde(default = "default_tnom")]
    pub tnom: Numeric,
    /// RCO - intrinsic collector resistance (quasisaturation), Ohms.
    #[serde(default)]
    pub rco: Option<Numeric>,
    /// VO - epitaxial drift saturation voltage (quasisaturation), V.
    #[serde(default)]
    pub vo: Numeric,
    /// GAMMA - epitaxial doping factor (quasisaturation).
    #[serde(default)]
    pub gamma: Numeric,
    /// QCO - epitaxial charge coefficient (quasisaturation), C.
    #[serde(default)]
    pub qco: Numeric,
}

const fn default_xcjc() -> Numeric {
    1.0
}

const fn default_vjs() -> Numeric {
    0.75
}

const fn default_eg() -> Numeric {
    1.11
}

const fn default_xti() -> Numeric {
    3.0
}

const fn default_tnom() -> Numeric {
    300.15
}

const fn default_fc() -> Numeric {
    0.5
}

#[derive(Debug, Deserialize, Serialize)]
pub struct SerdeBjt0 {
    pub name: String,
    pub base: String,
    pub collector: String,
    pub emitter: String,
    pub options: Option<Bjt0OptionsSerde>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct SerdeBjt1 {
    pub name: String,
    pub base: String,
    pub collector: String,
    pub emitter: String,
    pub options: Option<Box<Bjt1OptionsSerde>>,
}

impl ProcessSerdeElement for SerdeBjt0 {
    fn process(
        &self,
        variables: &mut Vec<Variable>,
        var_map: &mut HashMap<Arc<str>, usize>,
    ) -> Element {
        let options = self.options.as_ref().map(|opts| super::bjt0::Bjt0Options {
            transistor_type: super::bjt0::TransistorType::default(),
            is: opts.is,
            n: opts.n,
            beta: opts.beta,
            early_voltage: opts.early_voltage,
            br: 1.0,
            nr: 1.0,
            var: 100.0,
            ikf: None,
            ikr: None,
            rb: None,
            re: None,
            rc: None,
            ise: None,
            isc: None,
            ne: 1.5,
            nc: 2.0,
            cje: None,
            cjc: None,
            vje: 0.75,
            vjc: 0.75,
            mje: 0.33,
            mjc: 0.33,
            tf: None,
            tr: None,
            // P2 defaults
            xti: 3.0,
            eg: 1.11,
            tnom: 300.15,
            xtf: None,
            vtf: None,
            itf: None,
            ptf: None,
            kf: None,
            af: None,
            cjs: None,
            mjs: 0.5,
            vjs: 0.75,
        });

        let bjt = Bjt0Bundle::new(
            Arc::from(self.name.as_str()),
            get_variable(self.base.as_str(), Unit::Volt, variables, var_map),
            get_variable(self.collector.as_str(), Unit::Volt, variables, var_map),
            get_variable(self.emitter.as_str(), Unit::Volt, variables, var_map),
            options,
            None,
        );
        Element::Bjt0(bjt)
    }
}

impl ProcessSerdeElement for SerdeBjt1 {
    fn process(
        &self,
        variables: &mut Vec<Variable>,
        var_map: &mut HashMap<Arc<str>, usize>,
    ) -> Element {
        let options = self
            .options
            .as_deref()
            .map(|opts| super::bjt1::Bjt1Options {
                is: opts.is,
                n: opts.n,
                beta: opts.beta,
                va: opts.va,
                cje: opts.cje,
                cjc: opts.cjc,
                tf: opts.tf,
                tr: opts.tr,
                fc: opts.fc,
                xcjc: opts.xcjc,
                cjs: opts.cjs,
                vjs: opts.vjs,
                mjs: opts.mjs,
                xtf: opts.xtf,
                vtf: opts.vtf,
                itf: opts.itf,
                ptf: opts.ptf,
                eg: opts.eg,
                xti: opts.xti,
                xtb: opts.xtb,
                tnom: opts.tnom,
                rco: opts.rco,
                vo: opts.vo,
                gamma: opts.gamma,
                qco: opts.qco,
                ..Default::default()
            });

        let bjt = Bjt1Bundle::new(
            Arc::from(self.name.as_str()),
            get_variable(self.base.as_str(), Unit::Volt, variables, var_map),
            get_variable(self.collector.as_str(), Unit::Volt, variables, var_map),
            get_variable(self.emitter.as_str(), Unit::Volt, variables, var_map),
            options,
            None,
        );
        Element::Bjt1(bjt)
    }
}
