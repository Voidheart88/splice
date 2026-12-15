//! Junction Field-Effect Transistor (JFET) models
//!
//! Supports both N-channel (NJF) and P-channel (PJF) devices
//! using the Shichman-Hodges model.

pub mod jfet0;
pub mod spice;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::sync::Arc;

use crate::spot::Numeric;

/// JFET channel type for polarity handling
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelType {
    #[default]
    NChannel, // NJF
    PChannel, // PJF
}

impl ChannelType {
    /// Returns the sign for polarity handling
    pub fn sign(self) -> f64 {
        match self {
            Self::NChannel => 1.0,
            Self::PChannel => -1.0,
        }
    }
}

/// JFET model parameters
#[derive(Debug, Clone, PartialEq)]
pub struct JfetOptions {
    pub beta: Numeric,   // Transconductance parameter (A/V²)
    pub vto: Numeric,    // Threshold voltage (V)
    pub lambda: Numeric, // Channel-length modulation (1/V)
    pub is: Numeric,     // Gate junction saturation current (A)
    pub n: Numeric,      // Gate junction emission coefficient
    pub pb: Numeric,     // Gate junction built-in potential (V)
    pub cgd: Numeric,    // Gate-drain capacitance (F)
    pub cgs: Numeric,    // Gate-source capacitance (F)
    pub fc: Numeric,     // Forward bias depletion capacitance coefficient
    pub ikf: Numeric,    // Corner current for beta knee (A)
    pub br: Numeric,     // Reverse beta
    pub nrs: Numeric,    // Source resistance multiplier
    pub nrd: Numeric,    // Drain resistance multiplier
}

impl Default for JfetOptions {
    fn default() -> Self {
        Self {
            beta: 1e-4,
            vto: -2.0, // Default for NJF
            lambda: 0.0,
            is: 1e-14,
            n: 1.0,
            pb: 0.8,
            cgd: 0.0,
            cgs: 0.0,
            fc: 0.5,
            ikf: f64::INFINITY,
            br: 0.1,
            nrs: 0.0,
            nrd: 0.0,
        }
    }
}

/// JFET bundle with instance data
#[derive(Debug, Clone, PartialEq)]
pub struct Jfet0Bundle {
    pub name: Arc<str>,
    pub drain: Option<crate::models::Variable>,
    pub gate: Option<crate::models::Variable>,
    pub source: Option<crate::models::Variable>,
    pub model_name: Option<Arc<str>>,
    pub options: JfetOptions,
    pub channel: ChannelType,
}

impl Jfet0Bundle {
    pub fn new(
        name: Arc<str>,
        channel: ChannelType,
        options: JfetOptions,
        model_name: Option<Arc<str>>,
    ) -> Self {
        Self {
            name,
            drain: None,
            gate: None,
            source: None,
            model_name,
            options,
            channel,
        }
    }

    pub fn with_indices(
        name: Arc<str>,
        drain: Option<crate::models::Variable>,
        gate: Option<crate::models::Variable>,
        source: Option<crate::models::Variable>,
        channel: ChannelType,
        options: JfetOptions,
        model_name: Option<Arc<str>>,
    ) -> Self {
        Self {
            name,
            drain,
            gate,
            source,
            model_name,
            options,
            channel,
        }
    }

    /// Returns drain variable index
    pub fn d_idx(&self) -> Option<usize> {
        self.drain.as_ref().map(|v| v.idx())
    }

    /// Returns gate variable index
    pub fn g_idx(&self) -> Option<usize> {
        self.gate.as_ref().map(|v| v.idx())
    }

    /// Returns source variable index
    pub fn s_idx(&self) -> Option<usize> {
        self.source.as_ref().map(|v| v.idx())
    }

    /// Returns the element name
    pub fn name(&self) -> Arc<str> {
        self.name.clone()
    }

    /// Returns the triple indices for MNA stamping
    ///
    /// Must mirror the positions stamped by `triples_from` for every
    /// terminal combination, including partial connections (terminals
    /// at ground are absent but the remaining pair still stamps).
    pub fn stamp_indices(&self) -> Option<crate::models::triples::StampIndices<9>> {
        use crate::models::triples::StampIndices;
        match (self.d_idx(), self.g_idx(), self.s_idx()) {
            (Some(d), Some(g), Some(s)) => Some(StampIndices::new(&[
                (d, d),
                (d, g),
                (d, s),
                (g, d),
                (g, g),
                (g, s),
                (s, d),
                (s, g),
                (s, s),
            ])),
            (Some(d), Some(g), None) => Some(StampIndices::new(&[(d, d), (d, g), (g, d), (g, g)])),
            (Some(d), None, Some(s)) => Some(StampIndices::new(&[(d, d), (d, s), (s, d), (s, s)])),
            (None, Some(g), Some(s)) => Some(StampIndices::new(&[(g, g), (g, s), (s, g), (s, s)])),
            (Some(d), None, None) => Some(StampIndices::new(&[(d, d)])),
            (None, Some(g), None) => Some(StampIndices::new(&[(g, g)])),
            (None, None, Some(s)) => Some(StampIndices::new(&[(s, s)])),
            (None, None, None) => None,
        }
    }

    /// Resolve model parameters from SPICE .model directive
    pub fn resolve_model(
        &mut self,
        model_registry: &HashMap<String, crate::frontends::spice::ModelParams>,
    ) {
        if let Some(model_name) = &self.model_name
            && let Some(model_params) = model_registry.get(model_name.as_ref())
        {
            // Set channel type from model type
            if model_params.model_type.eq_ignore_ascii_case("PJF") {
                self.channel = ChannelType::PChannel;
            } else {
                self.channel = ChannelType::NChannel; // Default to NJF
            }

            // Extract JFET parameters
            if let Some(beta) = model_params.extra.get("beta").copied() {
                self.options.beta = beta;
            }
            if let Some(vto) = model_params.extra.get("vto").copied() {
                self.options.vto = vto;
            }
            if let Some(lambda) = model_params.extra.get("lambda").copied() {
                self.options.lambda = lambda;
            }
            if let Some(is) = model_params.extra.get("is").copied() {
                self.options.is = is;
            }
            if let Some(n) = model_params.extra.get("n").copied() {
                self.options.n = n;
            }
            if let Some(pb) = model_params.extra.get("pb").copied() {
                self.options.pb = pb;
            }
            if let Some(cgd) = model_params.extra.get("cgd").copied() {
                self.options.cgd = cgd;
            }
            if let Some(cgs) = model_params.extra.get("cgs").copied() {
                self.options.cgs = cgs;
            }
            if let Some(fc) = model_params.extra.get("fc").copied() {
                self.options.fc = fc;
            }
        }
    }
}
