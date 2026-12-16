use std::sync::Arc;

use num::{Complex, Zero};

use super::super::*;
use crate::frontends::spice::ModelParams;

/// Maximum Jacobian entries of one MOSFET: 3 channel blocks x 4 plus 5
/// capacitance blocks x 4.
const MAX_MOS_TRIPLES: usize = 32;

/// Maximum companion-current entries of one MOSFET (drain, source, gate, bulk).
const MAX_MOS_PAIRS: usize = 4;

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
    pub fn sign(&self) -> Numeric {
        match self {
            Self::NChannel => 1.0,
            Self::PChannel => -1.0,
        }
    }
}

/// MOSFET junction capacitance with depletion model.
///
/// C_j(V) = C_j0 / (1 - V/PB)^MJ
///
/// where:
/// - C_j0: Zero-bias junction capacitance
/// - PB: Built-in potential
/// - MJ: Grading coefficient
/// - V: Junction voltage (reverse bias positive)
fn junction_capacitance(v_junction: Numeric, cj0: Numeric, pb: Numeric, mj: Numeric) -> Numeric {
    if cj0 <= 0.0 {
        return 0.0;
    }

    // Limit voltage to avoid singularity
    let v_limited = v_junction.min(pb * 0.9);
    let factor = 1.0 - v_limited / pb;
    if factor <= 0.01 {
        // Near breakdown, cap at maximum
        cj0 / 0.01_f64.powf(mj)
    } else {
        cj0 / factor.powf(mj)
    }
}

/// MOSFET overlap capacitance (gate-source/drain).
///
/// C_overlap = CGSO × W (or CGDO × W)
/// where W is the channel width (assumed 1.0 if not specified)
fn overlap_capacitance(cg_per_meter: Option<Numeric>, width: Numeric) -> Numeric {
    cg_per_meter.map_or(0.0, |cg| cg * width)
}

/// Small-signal parameters for MOSFET AC analysis
#[derive(Debug, Clone, PartialEq, PartialOrd, Default)]
pub struct MOSFETACParams {
    pub gm: Numeric,  // Transconductance
    pub gds: Numeric, // Output conductance (drain-source)
    pub gmb: Numeric, // Body transconductance (back-gate effect)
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
}

impl Mos0Options {
    /// Effective transconductance parameter `KP·W/L`.
    pub fn effective_kp(&self) -> Numeric {
        self.kp * self.width / self.length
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
        }
    }
}

/// MOSFET evaluation at one bias point: terminal voltages and channel
/// current/conductances from a single LEVEL-dependent computation.
#[derive(Debug, Clone, Copy)]
struct MosEvaluation {
    g_voltage: Numeric,
    s_voltage: Numeric,
    d_voltage: Numeric,
    b_voltage: Numeric,
    v_gs: Numeric,
    v_bs: Numeric,
    v_gd: Numeric,
    v_bd: Numeric,
    i_ds: Numeric,
    g_ds: Numeric,
    g_m: Numeric,
    g_mb: Numeric,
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
    pub fn model_name(&self) -> Option<&Arc<str>> {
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
        let Some(model_name) = &self.model_name else {
            return;
        };
        let Some(model_params) = model_registry.get(model_name.as_ref()) else {
            return;
        };

        // Polarity from the model type
        self.options.channel = if model_params.model_type.eq_ignore_ascii_case("PMOS") {
            ChannelType::PChannel
        } else {
            ChannelType::NChannel
        };

        // Core DC parameters
        let extra = &model_params.extra;
        if let Some(vto) = extra.get("vto").copied() {
            self.options.vt0 = vto;
        }
        if let Some(kp) = extra.get("kp").copied() {
            self.options.kp = kp;
        }
        if let Some(lambda) = extra.get("lambda").copied() {
            self.options.lambda = Some(lambda);
        }
        if let Some(level) = extra.get("level").copied() {
            self.options.level = level;
        }

        // Geometry
        if let Some(length) = extra.get("l").copied() {
            self.options.length = length;
        }
        if let Some(width) = extra.get("w").copied() {
            self.options.width = width;
        }

        // Body effect and capacitances
        if let Some(gamma) = extra.get("gamma").copied() {
            self.options.gamma = Some(gamma);
        }
        if let Some(phi) = extra.get("phi").copied() {
            self.options.phi = phi;
        }
        if let Some(theta) = extra.get("theta").copied() {
            self.options.theta = Some(theta);
        }
        if let Some(delta) = extra.get("delta").copied() {
            self.options.delta = Some(delta);
        }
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

    /// Compute MOSFET terminal capacitances at operating point.
    ///
    /// Returns (Cgs, Cgd, Cgb, Cbd, Cbs) including:
    /// - Overlap capacitances (CGSO, CGDO, CGBO)
    /// - Junction capacitances (CBD, CBS)
    /// - Intrinsic capacitances (from channel charge)
    pub fn capacitances(
        &self,
        v_gs: Numeric,
        v_gd: Numeric,
        v_bd: Numeric,
        v_bs: Numeric,
    ) -> (Numeric, Numeric, Numeric, Numeric, Numeric) {
        let opts = &self.options;

        // Overlap capacitances (assume W=1.0m for now)
        let cgs_overlap = overlap_capacitance(opts.cgso, 1.0);
        let cgd_overlap = overlap_capacitance(opts.cgdo, 1.0);
        let cgb_overlap = overlap_capacitance(opts.cgbo, 1.0);

        // Junction capacitances
        let cbd = opts
            .cbd
            .map_or(0.0, |cj0| junction_capacitance(v_bd, cj0, opts.pb, opts.mj));
        let cbs = opts
            .cbs
            .map_or(0.0, |cj0| junction_capacitance(v_bs, cj0, opts.pb, opts.mj));

        // Intrinsic capacitances (simplified model based on operating region)
        let v_th = opts.gamma.map_or(opts.vt0, |gamma| {
            let phi = opts.phi;
            let sqrt_phi = phi.sqrt();
            let sqrt_phi_vbs = (phi - v_bs).max(0.01).sqrt();
            gamma.mul_add(sqrt_phi_vbs - sqrt_phi, opts.vt0)
        });

        let v_gs_eff = v_gs - v_th;
        let v_ds = v_gs - v_gd;

        // Intrinsic capacitances depend on operating region
        let (cgs_intrinsic, cgd_intrinsic) = if v_gs_eff <= 0.0 {
            // Cutoff: no channel
            (0.0, 0.0)
        } else if v_ds < v_gs_eff && v_ds > 0.0 {
            // Triode: symmetric channel
            let cox_total = 0.5 * opts.kp; // Simplified oxide capacitance
            (cox_total, cox_total)
        } else {
            // Saturation: channel pinched off at drain
            let cox_total = opts.kp; // Simplified oxide capacitance
            (2.0 * cox_total / 3.0, 0.0)
        };

        // Total capacitances
        let cgs = cgs_overlap + cgs_intrinsic;
        let cgd = cgd_overlap + cgd_intrinsic;
        let cgb = cgb_overlap;

        (cgs, cgd, cgb, cbd, cbs)
    }

    /// Set small-signal AC mode parameters
    pub fn set_ac_mode(&mut self, params: MOSFETACParams) {
        self.ac_mode = Some(params);
    }

    /// Clear AC mode, return to nonlinear mode
    pub fn clear_ac_mode(&mut self) {
        self.ac_mode = None;
    }

    /// Check if in AC mode
    pub fn is_in_ac_mode(&self) -> bool {
        self.ac_mode.is_some()
    }

    /// Compute small-signal parameters at operating point.
    ///
    /// The body-source voltage is part of the call signature but the
    /// simplified model uses a constant body transconductance.
    pub fn small_signal_params(
        &self,
        v_gs: Numeric,
        v_ds: Numeric,
        v_bs: Numeric,
        i_d: Numeric,
    ) -> MOSFETACParams {
        // Body effect: Vth = VTO + GAMMA * (sqrt(PHI - V_BS) - sqrt(PHI))
        let vth = self.options.gamma.map_or(self.options.vt0, |gamma| {
            let phi = self.options.phi;
            let sqrt_phi = phi.sqrt();
            let sqrt_phi_vbs = (phi - v_bs).max(0.01).sqrt();
            gamma.mul_add(sqrt_phi_vbs - sqrt_phi, self.options.vt0)
        });

        let v_overdrive_eff = v_gs - vth;

        // In saturation: g_m = 2*I_D / (V_GS - V_th)
        let gm = if v_overdrive_eff > 0.01 {
            2.0 * i_d / v_overdrive_eff
        } else {
            1e-6 // Cutoff or weak inversion
        };

        // Output conductance (channel length modulation): gds = LAMBDA * I_D
        let gds = self.options.lambda.map_or_else(
            || if v_ds > 0.0 { gm / 100.0 } else { 1e-6 },
            |lambda| if v_ds > 0.0 { lambda * i_d } else { 1e-6 },
        );

        // Body transconductance: gmb = gm * GAMMA / (2 * sqrt(PHI - V_BS))
        let gmb = self.options.gamma.map_or(1e-6, |gamma| {
            let phi = self.options.phi;
            let sqrt_phi_vbs = (phi - v_bs).max(0.01).sqrt();
            gm * gamma / (2.0 * sqrt_phi_vbs)
        });

        MOSFETACParams { gm, gds, gmb }
    }

    /// Returns a reference to the triples representing matrix A.
    /// Implements complete MOSFET model with LEVEL switching and capacitance stamping.
    pub fn triples(&self, x_vec: &[Numeric]) -> Triples<Numeric, MAX_MOS_TRIPLES> {
        // Check AC mode first
        if let Some(params) = &self.ac_mode {
            return self.ac_triples_numeric(params);
        }

        self.triples_from(&self.evaluate(x_vec))
    }

    /// Evaluates channel and junction voltages at the solution `x_vec`.
    fn evaluate(&self, x_vec: &[Numeric]) -> MosEvaluation {
        let opts = &self.options;
        let level = opts.level as i32;

        let g_voltage = self.g_idx().map_or_else(Numeric::zero, |idx| x_vec[idx]);
        let s_voltage = self.s_idx().map_or_else(Numeric::zero, |idx| x_vec[idx]);
        let d_voltage = self.d_idx().map_or_else(Numeric::zero, |idx| x_vec[idx]);
        let b_voltage = self.b_idx().map_or_else(Numeric::zero, |idx| x_vec[idx]);

        let v_gs = g_voltage - s_voltage;
        let v_ds = d_voltage - s_voltage;
        let v_bs = b_voltage - s_voltage;
        let v_gd = g_voltage - d_voltage;
        let v_bd = b_voltage - d_voltage;

        // Threshold voltage with body effect
        let vth = opts.gamma.map_or(opts.vt0, |gamma| {
            let phi = opts.phi;
            let sqrt_phi = phi.sqrt();
            let sqrt_phi_vbs = (phi - v_bs).max(0.01).sqrt();
            gamma.mul_add(sqrt_phi_vbs - sqrt_phi, opts.vt0)
        });

        let v_gs_eff = v_gs - vth;
        let kp = opts.effective_kp();
        let lambda = opts.lambda.unwrap_or(0.0);

        // LEVEL-dependent channel current and conductances
        let (i_ds, g_ds, g_m, g_mb) = match level {
            1 => self.level1_current(v_gs_eff, v_ds, kp, lambda),
            2 => self.level2_current(v_gs_eff, v_ds, v_bs, kp, lambda, opts),
            3 => self.level3_current(v_gs_eff, v_ds, v_bs, kp, lambda, opts),
            _ => self.level1_current(v_gs_eff, v_ds, kp, lambda),
        };

        MosEvaluation {
            g_voltage,
            s_voltage,
            d_voltage,
            b_voltage,
            v_gs,
            v_bs,
            v_gd,
            v_bd,
            i_ds,
            g_ds,
            g_m,
            g_mb,
        }
    }

    /// Returns the Jacobian and companion-current stamps from one evaluation.
    ///
    /// In AC mode only the small-signal Jacobian is meaningful, so the pairs
    /// are empty. `temp` is the circuit temperature in kelvin.
    pub fn nonlinear_stamps(
        &self,
        x_vec: &[Numeric],
        temp: Numeric,
    ) -> (Triples<Numeric, MAX_MOS_TRIPLES>, Pairs<Numeric, 4>) {
        if let Some(params) = &self.ac_mode {
            return (self.ac_triples_numeric(params), Pairs::new(&[]));
        }
        let eval = self.evaluate(x_vec);
        (self.triples_from(&eval), self.pairs_from(&eval, temp))
    }

    /// Builds the Jacobian stamps for an evaluated bias point.
    fn triples_from(&self, eval: &MosEvaluation) -> Triples<Numeric, MAX_MOS_TRIPLES> {
        let (g_ds, g_m, g_mb) = (eval.g_ds, eval.g_m, eval.g_mb);

        // Compute capacitances for AC/transient analysis
        let (cgs, cgd, cgb, cbd, cbs) =
            self.capacitances(eval.v_gs, eval.v_gd, eval.v_bs, eval.v_bs);

        // Build triples matrix (fixed capacity: no hot-loop allocation)
        let mut entries = [(0usize, 0usize, Numeric::zero()); MAX_MOS_TRIPLES];
        let mut n = 0usize;
        let mut push = |row: usize, col: usize, value: Numeric| {
            entries[n] = (row, col, value);
            n += 1;
        };

        // Drain-source conductance (g_ds)
        if let (Some(d), Some(s)) = (self.d_idx(), self.s_idx()) {
            push(d, d, g_ds);
            push(s, s, g_ds);
            push(d, s, -g_ds);
            push(s, d, -g_ds);
        }

        // VCCS: gm × V_gs (gate to drain-source)
        if let (Some(d), Some(s), Some(g)) = (self.d_idx(), self.s_idx(), self.g_idx()) {
            push(d, g, g_m);
            push(d, s, -g_m);
            push(s, g, -g_m);
            push(s, s, g_m);
        }

        // Body transconductance: gmb × V_bs (bulk to drain-source)
        if let (Some(d), Some(s), Some(b)) = (self.d_idx(), self.s_idx(), self.b_idx()) {
            push(d, b, g_mb);
            push(d, s, -g_mb);
            push(s, b, -g_mb);
            push(s, s, g_mb);
        }

        // Capacitance stamping (for AC analysis, sC becomes jωC)
        // Gate capacitances
        if let (Some(g), Some(s)) = (self.g_idx(), self.s_idx()) {
            // Cgs between gate and source
            if cgs > 1e-18 {
                push(g, g, cgs);
                push(s, s, cgs);
                push(g, s, -cgs);
                push(s, g, -cgs);
            }
        }

        if let (Some(g), Some(d)) = (self.g_idx(), self.d_idx()) {
            // Cgd between gate and drain
            if cgd > 1e-18 {
                push(g, g, cgd);
                push(d, d, cgd);
                push(g, d, -cgd);
                push(d, g, -cgd);
            }
        }

        if let (Some(g), Some(b)) = (self.g_idx(), self.b_idx()) {
            // Cgb between gate and bulk
            if cgb > 1e-18 {
                push(g, g, cgb);
                push(b, b, cgb);
                push(g, b, -cgb);
                push(b, g, -cgb);
            }
        }

        // Junction capacitances
        if let (Some(b), Some(d)) = (self.b_idx(), self.d_idx()) {
            // Cbd between bulk and drain
            if cbd > 1e-18 {
                push(b, b, cbd);
                push(d, d, cbd);
                push(b, d, -cbd);
                push(d, b, -cbd);
            }
        }

        if let (Some(b), Some(s)) = (self.b_idx(), self.s_idx()) {
            // Cbs between bulk and source
            if cbs > 1e-18 {
                push(b, b, cbs);
                push(s, s, cbs);
                push(b, s, -cbs);
                push(s, b, -cbs);
            }
        }

        Triples::new(&entries[..n])
    }

    /// Smooth Shichman-Hodges channel current and conductances.
    ///
    /// Clamps the drain-source voltage to the overdrive voltage
    /// (`min(v_ds, v_ov)`), so the triode/saturation transition is continuous
    /// in both current and conductance - important for Newton convergence.
    ///
    /// Returns `(i_ds, g_ds, g_m)` for normalized (positive) voltages.
    fn channel_equation(
        v_ov: Numeric,
        v_ds: Numeric,
        kp: Numeric,
        lambda: Numeric,
    ) -> (Numeric, Numeric, Numeric) {
        let v_ds_clamped = v_ds.min(v_ov);
        let clm = lambda.mul_add(v_ds, 1.0);
        let channel = v_ov.mul_add(v_ds_clamped, -(v_ds_clamped * v_ds_clamped / 2.0));

        let i_ds = kp * channel * clm;
        let g_ds = kp
            * ((v_ov - v_ds_clamped)
                .max(0.0)
                .mul_add(clm, channel * lambda));
        let g_m = kp * v_ds_clamped * clm;
        (i_ds, g_ds, g_m)
    }

    /// LEVEL=1: Shichman-Hodges square-law model
    /// Supports both NMOS (channel=+1) and PMOS (channel=-1)
    fn level1_current(
        &self,
        v_gs_eff: Numeric,
        v_ds: Numeric,
        kp: Numeric,
        lambda: Numeric,
    ) -> (Numeric, Numeric, Numeric, Numeric) {
        let sign = self.options.channel.sign();
        let v_ov = v_gs_eff * sign; // For PMOS: V_GS_eff becomes positive when ON

        if v_ov <= 0.0 {
            // Cutoff
            return (0.0, 1e-12, 1e-12, 1e-12);
        }

        let v_ds_abs = (v_ds * sign).max(0.0); // For PMOS: V_DS is typically negative
        let (i_ds, g_ds, g_m) = Self::channel_equation(v_ov, v_ds_abs, kp, lambda);

        // Current direction flipped for PMOS; body transconductance is zero (LEVEL=1)
        (i_ds * sign, g_ds.max(1e-12), g_m.max(1e-12), 1e-12)
    }

    /// LEVEL=2: Grove-Frohman model with bulk effect
    /// Supports both NMOS and PMOS
    fn level2_current(
        &self,
        v_gs_eff: Numeric,
        v_ds: Numeric,
        v_bs: Numeric,
        kp: Numeric,
        lambda: Numeric,
        opts: &Mos0Options,
    ) -> (Numeric, Numeric, Numeric, Numeric) {
        let sign = self.options.channel.sign();
        let v_ov = v_gs_eff * sign;
        let v_ds_abs = (v_ds * sign).max(0.0);
        let v_bs_abs = v_bs * sign;

        if v_ov <= 0.0 {
            return (0.0, 1e-12, 1e-12, 1e-12);
        }

        let (i_ds, g_ds, g_m) = Self::channel_equation(v_ov, v_ds_abs, kp, lambda);

        // Body transconductance
        let g_mb = opts.gamma.map_or(1e-12, |gamma| {
            let phi = opts.phi;
            let sqrt_phi_vbs = (phi - v_bs_abs).max(0.01).sqrt();
            g_m * gamma / (2.0 * sqrt_phi_vbs)
        });

        (i_ds * sign, g_ds.max(1e-12), g_m.max(1e-12), g_mb)
    }

    /// LEVEL=3: Semi-empirical short-channel model
    /// Supports both NMOS and PMOS
    fn level3_current(
        &self,
        v_gs_eff: Numeric,
        v_ds: Numeric,
        v_bs: Numeric,
        kp: Numeric,
        lambda: Numeric,
        opts: &Mos0Options,
    ) -> (Numeric, Numeric, Numeric, Numeric) {
        let sign = self.options.channel.sign();
        let v_ov = v_gs_eff * sign;
        let v_ds_abs = (v_ds * sign).max(0.0);
        let v_bs_abs = v_bs * sign;

        if v_ov <= 0.0 {
            return (0.0, 1e-12, 1e-12, 1e-12);
        }

        // Include mobility reduction (THETA)
        let theta = opts.theta.unwrap_or(0.0);
        let mobility_factor = 1.0 / theta.mul_add(v_ov.max(0.0), 1.0);

        // Include velocity saturation (DELTA)
        let delta = opts.delta.unwrap_or(0.0);
        let v_ds_eff = v_ds_abs / delta.mul_add(v_ds_abs.max(0.0), 1.0);

        let (i_ds, g_ds, g_m) =
            Self::channel_equation(v_ov, v_ds_eff, kp * mobility_factor, lambda);

        let g_mb = opts.gamma.map_or(1e-12, |gamma| {
            let phi = opts.phi;
            let sqrt_phi_vbs = (phi - v_bs_abs).max(0.01).sqrt();
            g_m * gamma / (2.0 * sqrt_phi_vbs)
        });

        (i_ds * sign, g_ds.max(1e-12), g_m.max(1e-12), g_mb)
    }

    /// Returns AC triples for small-signal analysis (Numeric version).
    /// Models the MOSFET as:
    /// - Drain-source conductance gds
    /// - VCCS from gate-source to drain-source with transconductance gm
    fn ac_triples_numeric(&self, params: &MOSFETACParams) -> Triples<Numeric, MAX_MOS_TRIPLES> {
        let gds = params.gds;
        let gm = params.gm;

        let (d_idx, s_idx, g_idx) = (self.d_idx(), self.s_idx(), self.g_idx());

        let mut triples = Vec::new();

        // Drain-source conductance (gds)
        if let (Some(d), Some(s)) = (d_idx, s_idx) {
            triples.push((d, d, gds));
            triples.push((s, s, gds));
            triples.push((d, s, -gds));
            triples.push((s, d, -gds));
        } else if let Some(d) = d_idx {
            triples.push((d, d, gds));
        } else if let Some(s) = s_idx {
            triples.push((s, s, gds));
        }

        // VCCS from gate-source to drain-source (gm)
        // I_ds = gm * (V_g - V_s)
        // Contributes: +gm to (d,g), -gm to (d,s), -gm to (s,g), +gm to (s,s)
        if let (Some(d), Some(s), Some(g)) = (d_idx, s_idx, g_idx) {
            triples.push((d, g, gm));
            triples.push((d, s, -gm));
            triples.push((s, g, -gm));
            triples.push((s, s, gm));
        } else if let (Some(d), Some(g)) = (d_idx, g_idx) {
            if let Some(s) = s_idx {
                triples.push((d, s, -gm));
            }
            triples.push((d, g, gm));
        }

        Triples::new(&triples)
    }

    /// Returns AC triples for small-signal analysis.
    /// Models the MOSFET as:
    /// - Drain-source conductance gds
    /// - VCCS from gate-source to drain-source with transconductance gm
    ///
    /// Capacity 8: the gds block stamps up to 4 entries and the gm block
    /// up to 4 more when all of drain, source and gate are connected.
    pub fn ac_triples(&self) -> Triples<ComplexNumeric, 8> {
        // Use stored AC parameters if available, otherwise compute from default operating point
        let params = self.ac_mode.as_ref().unwrap_or(&MOSFETACParams {
            gm: 1e-6,
            gds: 1e-6,
            gmb: 1e-6,
        });

        let gm_complex = Complex::new(params.gm, 0.0);
        let gds_complex = Complex::new(params.gds, 0.0);

        // Collect indices
        let (d_idx, s_idx, g_idx) = (self.d_idx(), self.s_idx(), self.g_idx());

        let mut triples = Vec::new();

        // Drain-source conductance (gds)
        if let (Some(d), Some(s)) = (d_idx, s_idx) {
            triples.push((d, d, gds_complex));
            triples.push((s, s, gds_complex));
            triples.push((d, s, -gds_complex));
            triples.push((s, d, -gds_complex));
        } else if let Some(d) = d_idx {
            triples.push((d, d, gds_complex));
        } else if let Some(s) = s_idx {
            triples.push((s, s, gds_complex));
        }

        // VCCS from gate-source to drain-source (gm)
        // I_ds = gm * (V_g - V_s)
        // Contributes: +gm to (d,g), -gm to (d,s), -gm to (s,g), +gm to (s,s)
        if let (Some(d), Some(s), Some(g)) = (d_idx, s_idx, g_idx) {
            triples.push((d, g, gm_complex));
            triples.push((d, s, -gm_complex));
            triples.push((s, g, -gm_complex));
            triples.push((s, s, gm_complex));
        } else if let (Some(d), Some(g)) = (d_idx, g_idx) {
            // Source grounded or not connected
            if let Some(s) = s_idx {
                triples.push((d, s, -gm_complex));
            }
            triples.push((d, g, gm_complex));
        }

        Triples::new(&triples)
    }

    /// Returns a reference to the triples representing matrix A.
    ///
    /// The stamps (channel conductances, transconductances and the
    /// capacitance companions) always land inside the terminal block
    /// `{d, g, s, b} × {d, g, s, b}`, independent of which terminals are
    /// grounded. The declared pattern is therefore the full cross product
    /// of the present terminals - a structural superset for every
    /// operating point, AC mode and partial connection.
    pub fn stamp_indices(&self) -> Option<StampIndices<16>> {
        let terminals = [self.d_idx(), self.g_idx(), self.s_idx(), self.b_idx()];
        let present: Vec<usize> = terminals.iter().flatten().copied().collect();
        if present.is_empty() {
            return None;
        }

        let mut indices = Vec::with_capacity(present.len() * present.len());
        present.iter().for_each(|&row| {
            present.iter().for_each(|&col| indices.push((row, col)));
        });
        Some(StampIndices::new(&indices))
    }

    /// Returns a reference to the pairs representing vector b.
    /// Implements complete MOSFET model with:
    /// - Channel current (LEVEL=1/2/3)
    /// - Bulk junction diode currents
    /// - Capacitance companion currents
    pub fn pairs(&self, x_vec: &[Numeric]) -> Pairs<Numeric, 4> {
        self.pairs_from(&self.evaluate(x_vec), TEMP)
    }

    /// Builds the companion-current stamps for an evaluated bias point.
    ///
    /// `temp` is the circuit temperature in kelvin.
    fn pairs_from(&self, eval: &MosEvaluation, temp: Numeric) -> Pairs<Numeric, 4> {
        let opts = &self.options;
        let (v_bs, v_bd) = (eval.v_bs, eval.v_bd);
        let (i_ds, g_ds, g_m, g_mb) = (eval.i_ds, eval.g_ds, eval.g_m, eval.g_mb);

        // Junction diode currents (bulk-drain and bulk-source)
        let vt = KB * temp / ELE_CHRG;
        let is = opts.is.unwrap_or(1e-14);

        let (i_bd, g_bd) = if is > 0.0 && v_bd > -5.0 * vt {
            let i_bd = is * (Numeric::exp((v_bd / vt).min(MAX_JUNCTION_EXPONENT)) - 1.0);
            let g_bd = (is / vt) * Numeric::exp((v_bd / vt).min(MAX_JUNCTION_EXPONENT));
            (i_bd, g_bd)
        } else {
            (0.0, 0.0)
        };

        let (i_bs, g_bs) = if is > 0.0 && v_bs > -5.0 * vt {
            let i_bs = is * (Numeric::exp((v_bs / vt).min(MAX_JUNCTION_EXPONENT)) - 1.0);
            let g_bs = (is / vt) * Numeric::exp((v_bs / vt).min(MAX_JUNCTION_EXPONENT));
            (i_bs, g_bs)
        } else {
            (0.0, 0.0)
        };

        // NR companion currents for junctions: Ieq = I - G×V
        let ieq_bd = Numeric::mul_add(g_bd, -v_bd, i_bd);
        let ieq_bs = Numeric::mul_add(g_bs, -v_bs, i_bs);

        // Capacitance companion currents are handled in transient analysis
        // For DC operating point, capacitances are open circuits (no current)
        // Set capacitance currents to zero for DC analysis

        // Newton-Raphson companion model: I_eq = I(V) - G(V)*V
        // For MOSFET: I_d depends on V_gs, V_ds, V_bs
        // dI_d = g_m*dV_gs + g_ds*dV_ds + g_mb*dV_bs
        //      = g_m*(dV_g-dV_s) + g_ds*(dV_d-dV_s) + g_mb*(dV_b-dV_s)
        //      = g_ds*dV_d + g_m*dV_g + g_mb*dV_b - (g_ds+g_m+g_mb)*dV_s
        // Gate has zero DC current (capacitive only)
        // Bulk has only junction diode currents

        // Total source conductance
        let g_s = g_ds + g_m + g_mb;

        // I_eq for drain: I_ds - (g_ds*v_d + g_m*v_g + g_mb*v_b - g_s*v_s)
        let channel_term = g_m.mul_add(eval.g_voltage, g_ds * eval.d_voltage);
        let bulk_term = g_mb.mul_add(eval.b_voltage, channel_term);
        let i_ds_eq = i_ds - g_s.mul_add(-eval.s_voltage, bulk_term);

        // Build pairs based on terminal configuration
        let mut entries = [(0usize, Numeric::zero()); MAX_MOS_PAIRS];
        let mut n = 0usize;
        let mut push = |node: usize, value: Numeric| {
            entries[n] = (node, value);
            n += 1;
        };

        // Drain current: -I_ds_eq - I_bd_eq
        if let Some(d) = self.d_idx() {
            let mut i_d = -i_ds_eq;
            if self.b_idx().is_some() {
                i_d -= ieq_bd;
            }
            push(d, i_d);
        }

        // Source current: +I_ds_eq - I_bs_eq
        if let Some(s) = self.s_idx() {
            let mut i_s = i_ds_eq;
            if self.b_idx().is_some() {
                i_s -= ieq_bs;
            }
            push(s, i_s);
        }

        // Gate current: ZERO (no DC current into gate - purely capacitive)
        if let Some(g) = self.g_idx() {
            push(g, Numeric::zero());
        }

        // Bulk current: only junction diode companion currents
        if let Some(b) = self.b_idx() {
            let i_b = ieq_bd + ieq_bs;
            push(b, i_b);
        }

        Pairs::new(&entries[..n])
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
