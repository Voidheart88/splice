//! MOSFET model (LEVEL 1-3).
//!
//! The stamps are grouped by contribution: [`nonlinear`] holds the channel,
//! body and junction stamps evaluated per Newton iteration, [`reactive`] the
//! small-signal AC model.

pub mod help;
pub mod nonlinear;
pub mod reactive;

use std::sync::Arc;

use super::super::*;
use crate::frontends::spice::{ModelParams, ModelType};

/// Maximum Jacobian entries of one MOSFET: 3 channel blocks x 4 plus 5
/// capacitance blocks x 4.
const MAX_MOS_TRIPLES: usize = 48;

/// Maximum companion-current entries of one MOSFET (drain, source, gate, bulk).
const MAX_MOS_PAIRS: usize = 16;

/// MOSFET channel type
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelType {
    #[default]
    NChannel, // NMOS
    PChannel, // PMOS
}

impl ChannelType {
    /// Get the sign multiplier for channel type
    /// NMOS: +1.0, PMOS: -1.0
    pub const fn sign(&self) -> Numeric {
        match self {
            Self::NChannel => 1.0,
            Self::PChannel => -1.0,
        }
    }
}

/// Small-signal parameters for MOSFET AC analysis
#[derive(Debug, Clone, PartialEq, PartialOrd, Default)]
pub struct MOSFETACParams {
    pub gm: Numeric,   // Transconductance
    pub gds: Numeric,  // Output conductance (drain-source)
    pub gmb: Numeric,  // Body transconductance (back-gate effect)
    pub c_gs: Numeric, // Gate-source capacitance
    pub c_gd: Numeric, // Gate-drain capacitance
    pub c_gb: Numeric, // Gate-bulk capacitance
    pub c_bd: Numeric, // Bulk-drain junction capacitance
    pub c_bs: Numeric, // Bulk-source junction capacitance
}

/// A structure representing a Mos0 Mosfet.
#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub struct Mos0Bundle {
    name: Arc<str>,
    gate: Option<Variable>,
    drain: Option<Variable>,
    source: Option<Variable>,
    bulk: Option<Variable>, // Bulk/substrate terminal (optional)
    options: Mos0Options,
    ac_mode: Option<MOSFETACParams>, // Small-signal parameters (None = nonlinear mode)
    model_name: Option<Arc<str>>,    // Name from a .model directive
}

/// MOSFET model parameters (P0-P2: DC + capacitance + advanced effects)
#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub struct Mos0Options {
    // Channel type
    pub channel: ChannelType, // N-channel or P-channel
    // P0: Core DC parameters (LEVEL=1 Shichman-Hodges)
    pub vt0: Numeric, // VTO - Threshold voltage (sign adjusted for channel type)
    pub kp: Numeric,  // KP - Transconductance parameter
    pub lambda: Option<Numeric>, // LAMBDA - Channel-length modulation (1/V)
    pub level: Numeric, // LEVEL - Model level (1, 2, or 3)
    pub length: Numeric, // L - Channel length (m)
    pub width: Numeric, // W - Channel width (m)
    // P1: Body effect and capacitances (LEVEL=2)
    pub gamma: Option<Numeric>, // GAMMA - Bulk threshold parameter (V^½)
    pub phi: Numeric,           // PHI - Surface inversion potential (V)
    pub tox: Option<Numeric>,   // TOX - Gate oxide thickness (m)
    pub cgso: Option<Numeric>,  // CGSO - Gate-source overlap cap/m (F/m)
    pub cgdo: Option<Numeric>,  // CGDO - Gate-drain overlap cap/m (F/m)
    pub cgbo: Option<Numeric>,  // CGBO - Gate-bulk overlap cap/m (F/m)
    pub cbd: Option<Numeric>,   // CBD - Bulk-drain zero-bias depletion cap (F)
    pub cbs: Option<Numeric>,   // CBS - Bulk-source zero-bias depletion cap (F)
    pub pb: Numeric,            // PB - Bulk junction potential (V)
    pub mj: Numeric,            // MJ - Bulk junction grading coefficient
    pub is: Option<Numeric>,    // IS - Bulk junction saturation current (A)
    // P1: Process parameters (LEVEL=2)
    pub nsub: Option<Numeric>, // NSUB - Substrate doping (1/cm³)
    pub uo: Option<Numeric>,   // UO - Surface mobility (cm²/V·s)
    pub ld: Option<Numeric>,   // LD - Lateral diffusion length (m)
    // P2: Short-channel effects (LEVEL=3)
    pub theta: Option<Numeric>, // THETA - Mobility modulation (1/V)
    pub delta: Option<Numeric>, // DELTA - Depletion width factor
    pub rds: Option<Numeric>,   // RDS - Drain/source resistance (Ω)
    // P2: Temperature modeling
    pub xti: Numeric,  // XTI - IS temperature exponent
    pub eg: Numeric,   // EG - Bandgap voltage (eV)
    pub tnom: Numeric, // TNOM - Nominal temperature (K)
    // Noise
    /// KF - flicker noise coefficient.
    pub kf: Option<Numeric>,
    /// AF - flicker noise exponent.
    pub af: Option<Numeric>,
}

impl Mos0Options {
    /// Effective transconductance parameter `KP·W/L`.
    pub fn effective_kp(&self) -> Numeric {
        // LD shrinks the channel from both sides.
        let ld = self.ld.unwrap_or_default();
        let length = (2.0 as Numeric).mul_add(-ld, self.length).max(1e-9);
        self.kp * self.width / length
    }

    /// Create new MOSFET options with custom parameters
    pub fn new(kp: Numeric, vt0: Numeric) -> Self {
        Self {
            kp,
            vt0,
            ..Default::default()
        }
    }

    /// Create new MOSFET options with full parameter control
    pub fn new_full(
        vt0: Numeric,
        kp: Numeric,
        lambda: Option<Numeric>,
        level: Numeric,
        gamma: Option<Numeric>,
        phi: Numeric,
    ) -> Self {
        Self {
            vt0,
            kp,
            lambda,
            level,
            gamma,
            phi,
            ..Default::default()
        }
    }
}

impl Default for Mos0Options {
    fn default() -> Self {
        Self {
            channel: ChannelType::default(), // Default N-channel
            vt0: 0.43,                       // Default VTO (threshold voltage)
            kp: 118e-6,                      // Default KP (transconductance)
            lambda: None,                    // No channel-length modulation by default
            level: 1.0,                      // Default LEVEL=1 (Shichman-Hodges)
            length: 100e-6,                  // Default L = 100 µm
            width: 100e-6,                   // Default W = 100 µm
            // P1 defaults: Body effect and capacitances
            gamma: None, // No body effect by default
            phi: 0.7,    // Default PHI (surface potential)
            tox: None,   // No oxide thickness by default
            cgso: None,  // No overlap capacitance by default
            cgdo: None,  // No overlap capacitance by default
            cgbo: None,  // No overlap capacitance by default
            cbd: None,   // No junction capacitance by default
            cbs: None,   // No junction capacitance by default
            pb: 0.8,     // Default PB (junction potential)
            mj: 0.5,     // Default MJ (grading coefficient)
            is: None,    // No junction saturation current by default
            // P1: Process parameters
            nsub: None, // No substrate doping by default
            uo: None,   // No surface mobility by default
            ld: None,   // No lateral diffusion by default
            // P2: Short-channel effects
            theta: None, // No mobility modulation by default
            delta: None, // No depletion width factor by default
            rds: None,   // No drain/source resistance by default
            // P2: Temperature
            xti: 3.0,     // Default XTI (IS temp exponent)
            eg: 1.11,     // Default EG (Si bandgap)
            tnom: 300.15, // Default TNOM (27°C in Kelvin)
            // Noise
            kf: None,
            af: None,
        }
    }
}

impl Mos0Bundle {
    pub fn new(
        name: Arc<str>,
        gate: Option<Variable>,
        drain: Option<Variable>,
        source: Option<Variable>,
        bulk: Option<Variable>,
        options: Option<Mos0Options>,
    ) -> Self {
        Self {
            name,
            gate,
            drain,
            source,
            bulk,
            options: options.unwrap_or_default(),
            ac_mode: None,
            model_name: None,
        }
    }

    /// Returns the model name if a `.model` directive was found.
    pub const fn model_name(&self) -> Option<&Arc<str>> {
        self.model_name.as_ref()
    }

    /// Sets the model name resolved from the element line.
    pub fn set_model_name(&mut self, model_name: Option<Arc<str>>) {
        self.model_name = model_name;
    }

    /// Resolve model parameters from the model registry.
    ///
    /// If a model name is set and found in the registry, overrides MOSFET
    /// parameters and channel polarity. Called once during simulation setup,
    /// NOT inside `triples()` (performance critical path).
    pub fn resolve_model(&mut self, model_registry: &HashMap<String, ModelParams>) {
        mos0_resolve_model(
            self.model_name.as_deref(),
            model_registry,
            &mut self.options,
        );
    }

    /// Returns the name of the MOSFET bundle.
    pub fn name(&self) -> Arc<str> {
        self.name.clone()
    }

    /// Returns the gate terminal
    pub const fn gate(&self) -> Option<&Variable> {
        self.gate.as_ref()
    }

    /// Returns the drain terminal
    pub const fn drain(&self) -> Option<&Variable> {
        self.drain.as_ref()
    }

    /// Returns the source terminal
    pub const fn source(&self) -> Option<&Variable> {
        self.source.as_ref()
    }

    /// Returns the bulk terminal
    pub const fn bulk(&self) -> Option<&Variable> {
        self.bulk.as_ref()
    }

    /// Returns the options
    pub const fn options(&self) -> &Mos0Options {
        &self.options
    }

    pub fn g_idx(&self) -> Option<usize> {
        self.gate.as_ref().map(|v| v.idx())
    }

    pub fn d_idx(&self) -> Option<usize> {
        self.drain.as_ref().map(|v| v.idx())
    }

    pub fn s_idx(&self) -> Option<usize> {
        self.source.as_ref().map(|v| v.idx())
    }

    pub fn b_idx(&self) -> Option<usize> {
        self.bulk.as_ref().map(|v| v.idx())
    }
}

/// Resolves model parameters from the registry (free function).
///
/// The established free-function pattern: the device store's setup path
/// calls it per device, the bundle's `resolve_model` delegates to it.
pub fn mos0_resolve_model(
    model_name: Option<&str>,
    model_registry: &HashMap<String, ModelParams>,
    options: &mut Mos0Options,
) {
    let Some(model_name) = model_name else {
        return;
    };
    let Some(model_params) = model_registry.get(model_name).or_else(|| {
        model_registry
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(model_name))
            .map(|(_, value)| value)
    }) else {
        return;
    };

    // Polarity from the model type
    options.channel = if model_params.model_type == ModelType::Pmos {
        ChannelType::PChannel
    } else {
        ChannelType::NChannel
    };

    // Core DC parameters
    let params = &model_params.params;
    if let Some(vto) = params.get("vto").copied() {
        options.vt0 = vto;
    }
    if let Some(kp) = params.get("kp").copied() {
        options.kp = kp;
    }
    if let Some(lambda) = params.get("lambda").copied() {
        options.lambda = Some(lambda);
    }
    if let Some(level) = params.get("level").copied() {
        options.level = level;
    }

    // Geometry
    if let Some(length) = params.get("l").copied() {
        options.length = length;
    }
    if let Some(width) = params.get("w").copied() {
        options.width = width;
    }

    // Body effect and capacitances
    if let Some(gamma) = params.get("gamma").copied() {
        options.gamma = Some(gamma);
    }
    if let Some(phi) = params.get("phi").copied() {
        options.phi = phi;
    }
    if let Some(theta) = params.get("theta").copied() {
        options.theta = Some(theta);
    }
    if let Some(delta) = params.get("delta").copied() {
        options.delta = Some(delta);
    }

    // Oxide, process and capacitance parameters
    if let Some(tox) = params.get("tox").copied() {
        options.tox = Some(tox);
    }
    if let Some(nsub) = params.get("nsub").copied() {
        options.nsub = Some(nsub);
    }
    if let Some(uo) = params.get("uo").copied() {
        options.uo = Some(uo);
    }
    if let Some(ld) = params.get("ld").copied() {
        options.ld = Some(ld);
    }
    if let Some(rds) = params.get("rds").copied() {
        options.rds = Some(rds);
    }
    if let Some(cgso) = params.get("cgso").copied() {
        options.cgso = Some(cgso);
    }
    if let Some(cgdo) = params.get("cgdo").copied() {
        options.cgdo = Some(cgdo);
    }
    if let Some(cgbo) = params.get("cgbo").copied() {
        options.cgbo = Some(cgbo);
    }
    if let Some(cbd) = params.get("cbd").copied() {
        options.cbd = Some(cbd);
    }
    if let Some(cbs) = params.get("cbs").copied() {
        options.cbs = Some(cbs);
    }
    if let Some(pb) = params.get("pb").copied() {
        options.pb = pb;
    }
    if let Some(mj) = params.get("mj").copied() {
        options.mj = mj;
    }
    if let Some(is) = params.get("is").copied() {
        options.is = Some(is);
    }
    if let Some(kf) = params.get("kf").copied() {
        options.kf = Some(kf);
    }
    if let Some(af) = params.get("af").copied() {
        options.af = Some(af);
    }

    // Derived process parameters, as ngspice does when the card gives
    // the process (TOX with UO/NSUB) but not the extracted value.
    let cox = options.tox.map(|tox| EPS_OX / tox);
    if let (Some(uo), Some(cox), None) = (options.uo, cox, params.get("kp")) {
        // UO is cm^2/(V*s) in SPICE.
        options.kp = uo * 1e-4 * cox;
    }
    if let (Some(nsub), Some(cox), None) = (options.nsub, cox, params.get("gamma")) {
        // NSUB is cm^-3 in SPICE.
        options.gamma = Some((2.0 * ELE_CHRG * EPS_SI * nsub * 1e6).sqrt() / cox);
    }
}
