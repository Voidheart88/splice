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

use crate::frontends::spice::{ModelParams, ModelType};
use crate::models::Variable;
use crate::models::triples::StampIndices;
use crate::spot::Numeric;
use jfet0::JFETACParams;

/// JFET channel type for polarity handling
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelType {
    #[default]
    NChannel, // NJF
    PChannel, // PJF
}

impl ChannelType {
    /// Returns the sign for polarity handling
    pub const fn sign(self) -> f64 {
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
    pub drain: Option<Variable>,
    pub gate: Option<Variable>,
    pub source: Option<Variable>,
    pub model_name: Option<Arc<str>>,
    pub options: JfetOptions,
    pub channel: ChannelType,
    /// Small-signal parameters for AC analysis (None = nonlinear mode).
    pub ac_mode: Option<JFETACParams>,
}

impl Jfet0Bundle {
    pub const fn new(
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
            ac_mode: None,
        }
    }

    pub const fn with_indices(
        name: Arc<str>,
        drain: Option<Variable>,
        gate: Option<Variable>,
        source: Option<Variable>,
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
            ac_mode: None,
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
    pub fn stamp_indices(&self) -> Option<StampIndices<9>> {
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
    pub fn resolve_model(&mut self, model_registry: &HashMap<String, ModelParams>) {
        jfet_resolve_model(
            self.model_name.as_deref(),
            model_registry,
            &mut self.options,
            &mut self.channel,
        );
    }
}

/// Resolves model parameters from the registry (free function).
///
/// The established free-function pattern: the device store's setup path
/// calls it per device, the bundle's `resolve_model` delegates to it.
pub fn jfet_resolve_model(
    model_name: Option<&str>,
    model_registry: &HashMap<String, ModelParams>,
    options: &mut JfetOptions,
    channel: &mut ChannelType,
) {
    if let Some(model_name) = model_name
        && let Some(model_params) = model_registry.get(model_name)
    {
        // Set channel type from model type
        if model_params.model_type == ModelType::Pfet {
            *channel = ChannelType::PChannel;
        } else {
            *channel = ChannelType::NChannel; // Default to NJF
        }

        // Extract JFET parameters
        if let Some(beta) = model_params.params.get("beta").copied() {
            options.beta = beta;
        }
        if let Some(vto) = model_params.params.get("vto").copied() {
            options.vto = vto;
        }
        if let Some(lambda) = model_params.params.get("lambda").copied() {
            options.lambda = lambda;
        }
        if let Some(is) = model_params.params.get("is").copied() {
            options.is = is;
        }
        if let Some(n) = model_params.params.get("n").copied() {
            options.n = n;
        }
        if let Some(pb) = model_params.params.get("pb").copied() {
            options.pb = pb;
        }
        if let Some(cgd) = model_params.params.get("cgd").copied() {
            options.cgd = cgd;
        }
        if let Some(cgs) = model_params.params.get("cgs").copied() {
            options.cgs = cgs;
        }
        if let Some(fc) = model_params.params.get("fc").copied() {
            options.fc = fc;
        }
    }
}
