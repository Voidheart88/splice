use std::sync::Arc;

use num::{Complex, Zero};

use super::super::*;
use crate::models::terminal_utils::match_two_terminal;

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
    pub fn sign(&self) -> f64 {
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
#[derive(Debug, Clone, PartialEq, PartialOrd)]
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
    pub fn triples(&self, x_vec: &[Numeric]) -> Triples<Numeric, 20> {
        // Check AC mode first
        if let Some(params) = &self.ac_mode {
            return self.ac_triples_numeric(params);
        }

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

        // Compute threshold voltage with body effect
        let vth = opts.gamma.map_or(opts.vt0, |gamma| {
            let phi = opts.phi;
            let sqrt_phi = phi.sqrt();
            let sqrt_phi_vbs = (phi - v_bs).max(0.01).sqrt();
            gamma.mul_add(sqrt_phi_vbs - sqrt_phi, opts.vt0)
        });

        let v_gs_eff = v_gs - vth;
        let kp = opts.kp;
        let lambda = opts.lambda.unwrap_or(0.0);

        // LEVEL-dependent current model (only conductances used in triples)
        let (_, g_ds, g_m, g_mb) = match level {
            1 => self.level1_current(v_gs_eff, v_ds, kp, lambda),
            2 => self.level2_current(v_gs_eff, v_ds, v_bs, kp, lambda, opts),
            3 => self.level3_current(v_gs_eff, v_ds, v_bs, kp, lambda, opts),
            _ => self.level1_current(v_gs_eff, v_ds, kp, lambda),
        };

        // Compute capacitances for AC/transient analysis
        let (cgs, cgd, cgb, cbd, cbs) = self.capacitances(v_gs, v_gd, v_bs, v_bs);

        // Build triples matrix
        let mut triples = Vec::new();

        // Drain-source conductance (g_ds)
        if let (Some(d), Some(s)) = (self.d_idx(), self.s_idx()) {
            triples.push((d, d, g_ds));
            triples.push((s, s, g_ds));
            triples.push((d, s, -g_ds));
            triples.push((s, d, -g_ds));
        }

        // VCCS: gm × V_gs (gate to drain-source)
        if let (Some(d), Some(s), Some(g)) = (self.d_idx(), self.s_idx(), self.g_idx()) {
            triples.push((d, g, g_m));
            triples.push((d, s, -g_m));
            triples.push((s, g, -g_m));
            triples.push((s, s, g_m));
        }

        // Body transconductance: gmb × V_bs (bulk to drain-source)
        if let (Some(d), Some(s), Some(b)) = (self.d_idx(), self.s_idx(), self.b_idx()) {
            triples.push((d, b, g_mb));
            triples.push((d, s, -g_mb));
            triples.push((s, b, -g_mb));
            triples.push((s, s, g_mb));
        }

        // Capacitance stamping (for AC analysis, sC becomes jωC)
        // Gate capacitances
        if let (Some(g), Some(s)) = (self.g_idx(), self.s_idx()) {
            // Cgs between gate and source
            if cgs > 1e-18 {
                triples.push((g, g, cgs));
                triples.push((s, s, cgs));
                triples.push((g, s, -cgs));
                triples.push((s, g, -cgs));
            }
        }

        if let (Some(g), Some(d)) = (self.g_idx(), self.d_idx()) {
            // Cgd between gate and drain
            if cgd > 1e-18 {
                triples.push((g, g, cgd));
                triples.push((d, d, cgd));
                triples.push((g, d, -cgd));
                triples.push((d, g, -cgd));
            }
        }

        if let (Some(g), Some(b)) = (self.g_idx(), self.b_idx()) {
            // Cgb between gate and bulk
            if cgb > 1e-18 {
                triples.push((g, g, cgb));
                triples.push((b, b, cgb));
                triples.push((g, b, -cgb));
                triples.push((b, g, -cgb));
            }
        }

        // Junction capacitances
        if let (Some(b), Some(d)) = (self.b_idx(), self.d_idx()) {
            // Cbd between bulk and drain
            if cbd > 1e-18 {
                triples.push((b, b, cbd));
                triples.push((d, d, cbd));
                triples.push((b, d, -cbd));
                triples.push((d, b, -cbd));
            }
        }

        if let (Some(b), Some(s)) = (self.b_idx(), self.s_idx()) {
            // Cbs between bulk and source
            if cbs > 1e-18 {
                triples.push((b, b, cbs));
                triples.push((s, s, cbs));
                triples.push((b, s, -cbs));
                triples.push((s, b, -cbs));
            }
        }

        Triples::new(&triples)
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
        let v_gs_eff_abs = v_gs_eff * sign; // For PMOS: V_GS_eff becomes positive when ON

        if v_gs_eff_abs <= 0.0 {
            // Cutoff
            return (0.0, 1e-12, 1e-12, 1e-12);
        }

        let v_ds_abs = v_ds * sign; // For PMOS: V_DS is typically negative

        let (i_ds, g_ds) = if v_ds_abs < v_gs_eff_abs && v_ds_abs > 0.0 {
            // Triode region
            let i_ds = kp * v_gs_eff_abs.mul_add(v_ds_abs, -(v_ds_abs * v_ds_abs / 2.0));
            let g_ds = kp * (v_gs_eff_abs - v_ds_abs);
            (i_ds * sign, g_ds.max(1e-12)) // Current direction flipped for PMOS
        } else {
            // Saturation region
            let i_d_sat = 0.5 * kp * v_gs_eff_abs * v_gs_eff_abs;
            let i_ds = i_d_sat * lambda.mul_add(v_ds_abs, 1.0);
            let g_ds = lambda * i_d_sat;
            (i_ds * sign, g_ds.max(1e-12)) // Current direction flipped for PMOS
        };

        // Transconductance
        let g_m = if v_ds_abs > 0.0 {
            kp * v_gs_eff_abs.min(v_ds_abs) * lambda.mul_add(v_ds_abs, 1.0)
        } else {
            1e-12
        };

        // Body transconductance (LEVEL=1 has no body effect)
        let g_mb = 1e-12;

        (i_ds, g_ds, g_m, g_mb)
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
        let v_gs_eff_abs = v_gs_eff * sign;
        let v_ds_abs = v_ds * sign;
        let v_bs_abs = v_bs * sign;

        if v_gs_eff_abs <= 0.0 {
            return (0.0, 1e-12, 1e-12, 1e-12);
        }

        let v_ds_sat = v_gs_eff_abs;

        let (i_ds, g_ds) = if v_ds_abs < v_ds_sat && v_ds_abs > 0.0 {
            // Triode with bulk effect
            let i_ds = kp * v_gs_eff_abs.mul_add(v_ds_abs, -(v_ds_abs * v_ds_abs / 2.0));
            let g_ds = kp * (v_gs_eff_abs - v_ds_abs);
            (i_ds * sign, g_ds.max(1e-12))
        } else {
            // Saturation with channel-length modulation
            let i_d_sat = 0.5 * kp * v_gs_eff_abs * v_gs_eff_abs;
            let i_ds = i_d_sat * lambda.mul_add(v_ds_abs, 1.0);
            let g_ds = lambda * i_d_sat;
            (i_ds * sign, g_ds.max(1e-12))
        };

        // Transconductance
        let g_m = kp * v_gs_eff_abs.min(v_ds_abs) * lambda.mul_add(v_ds_abs, 1.0);

        // Body transconductance
        let g_mb = opts.gamma.map_or(1e-12, |gamma| {
            let phi = opts.phi;
            let sqrt_phi_vbs = (phi - v_bs_abs).max(0.01).sqrt();
            g_m * gamma / (2.0 * sqrt_phi_vbs)
        });

        (i_ds, g_ds, g_m, g_mb)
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
        let v_gs_eff_abs = v_gs_eff * sign;
        let v_ds_abs = v_ds * sign;
        let v_bs_abs = v_bs * sign;

        if v_gs_eff_abs <= 0.0 {
            return (0.0, 1e-12, 1e-12, 1e-12);
        }

        // Include mobility reduction (THETA)
        let theta = opts.theta.unwrap_or(0.0);
        let mobility_factor = 1.0 / theta.mul_add(v_gs_eff_abs.max(0.0), 1.0);

        // Include velocity saturation (DELTA)
        let delta = opts.delta.unwrap_or(0.0);
        let v_ds_eff = v_ds_abs / delta.mul_add(v_ds_abs.max(0.0), 1.0);

        let (i_ds, g_ds) = if v_ds_eff < v_gs_eff_abs && v_ds_eff > 0.0 {
            // Triode with short-channel effects
            let i_ds =
                kp * mobility_factor * v_gs_eff_abs.mul_add(v_ds_eff, -(v_ds_eff * v_ds_eff / 2.0));
            let g_ds = kp * mobility_factor * (v_gs_eff_abs - v_ds_eff);
            (i_ds * sign, g_ds.max(1e-12))
        } else {
            // Saturation
            let i_d_sat = 0.5 * kp * mobility_factor * v_gs_eff_abs * v_gs_eff_abs;
            let i_ds = i_d_sat * lambda.mul_add(v_ds_abs, 1.0);
            let g_ds = lambda * i_d_sat;
            (i_ds * sign, g_ds.max(1e-12))
        };

        let g_m = kp * mobility_factor * v_gs_eff_abs.min(v_ds_abs) * lambda.mul_add(v_ds_abs, 1.0);

        let g_mb = opts.gamma.map_or(1e-12, |gamma| {
            let phi = opts.phi;
            let sqrt_phi_vbs = (phi - v_bs_abs).max(0.01).sqrt();
            g_m * gamma / (2.0 * sqrt_phi_vbs)
        });

        (i_ds, g_ds, g_m, g_mb)
    }

    /// Returns AC triples for small-signal analysis (Numeric version).
    /// Models the MOSFET as:
    /// - Drain-source conductance gds
    /// - VCCS from gate-source to drain-source with transconductance gm
    fn ac_triples_numeric(&self, params: &MOSFETACParams) -> Triples<Numeric, 20> {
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
    pub fn ac_triples(&self) -> Triples<ComplexNumeric, 4> {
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
    pub fn triple_idx(&self) -> Option<TripleIdx<4>> {
        match_two_terminal(
            self.d_idx(),
            self.s_idx(),
            |d, s| Some(TripleIdx::new(&[(d, d), (s, s), (d, s), (s, d)])),
            |d| Some(TripleIdx::new(&[(d, d)])),
            |s| Some(TripleIdx::new(&[(s, s)])),
            || Some(TripleIdx::new(&[])),
        )
    }

    /// Returns a reference to the pairs representing vector b.
    /// Implements complete MOSFET model with:
    /// - Channel current (LEVEL=1/2/3)
    /// - Bulk junction diode currents
    /// - Capacitance companion currents
    pub fn pairs(&self, x_vec: &[Numeric]) -> Pairs<Numeric, 4> {
        let opts = &self.options;
        let level = opts.level as i32;

        let g_voltage = self.g_idx().map_or_else(Numeric::zero, |idx| x_vec[idx]);
        let s_voltage = self.s_idx().map_or_else(Numeric::zero, |idx| x_vec[idx]);
        let d_voltage = self.d_idx().map_or_else(Numeric::zero, |idx| x_vec[idx]);
        let b_voltage = self.b_idx().map_or_else(Numeric::zero, |idx| x_vec[idx]);

        let v_gs = g_voltage - s_voltage;
        let v_ds = d_voltage - s_voltage;
        let v_bs = b_voltage - s_voltage;
        let v_bd = b_voltage - d_voltage;

        // Compute threshold voltage
        let vth = opts.gamma.map_or(opts.vt0, |gamma| {
            let phi = opts.phi;
            let sqrt_phi = phi.sqrt();
            let sqrt_phi_vbs = (phi - v_bs).max(0.01).sqrt();
            gamma.mul_add(sqrt_phi_vbs - sqrt_phi, opts.vt0)
        });

        let v_gs_eff = v_gs - vth;
        let kp = opts.kp;
        let lambda = opts.lambda.unwrap_or(0.0);

        // LEVEL-dependent channel current
        let i_ds = match level {
            1 => {
                let (i, _, _, _) = self.level1_current(v_gs_eff, v_ds, kp, lambda);
                i
            }
            2 => {
                let (i, _, _, _) = self.level2_current(v_gs_eff, v_ds, v_bs, kp, lambda, opts);
                i
            }
            3 => {
                // LEVEL=3: semi-empirical short-channel model
                let res = self.level3_current(v_gs_eff, v_ds, v_bs, kp, lambda, opts);
                let (i, _, _, _) = res;
                i
            }
            _ => {
                let (i, _, _, _) = self.level1_current(v_gs_eff, v_ds, kp, lambda);
                i
            }
        };

        // Junction diode currents (bulk-drain and bulk-source)
        let vt = 0.026; // Thermal voltage
        let is = opts.is.unwrap_or(1e-14);

        let (i_bd, g_bd) = if is > 0.0 && v_bd > -5.0 * vt {
            let i_bd = is * (Numeric::exp((v_bd / vt).min(40.0)) - 1.0);
            let g_bd = (is / vt) * Numeric::exp((v_bd / vt).min(40.0));
            (i_bd, g_bd)
        } else {
            (0.0, 0.0)
        };

        let (i_bs, g_bs) = if is > 0.0 && v_bs > -5.0 * vt {
            let i_bs = is * (Numeric::exp((v_bs / vt).min(40.0)) - 1.0);
            let g_bs = (is / vt) * Numeric::exp((v_bs / vt).min(40.0));
            (i_bs, g_bs)
        } else {
            (0.0, 0.0)
        };

        // NR companion currents for junctions: Ieq = I - G×V
        let ieq_bd = f64::mul_add(g_bd, -v_bd, i_bd);
        let ieq_bs = f64::mul_add(g_bs, -v_bs, i_bs);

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

        // Compute channel current companion model
        let (_, g_ds, g_m, g_mb) = match level {
            1 => self.level1_current(v_gs_eff, v_ds, kp, lambda),
            2 => self.level2_current(v_gs_eff, v_ds, v_bs, kp, lambda, opts),
            3 => self.level3_current(v_gs_eff, v_ds, v_bs, kp, lambda, opts),
            _ => self.level1_current(v_gs_eff, v_ds, kp, lambda),
        };

        // Total source conductance
        let g_s = g_ds + g_m + g_mb;

        // I_eq for drain: I_ds - (g_ds*v_d + g_m*v_g + g_mb*v_b - g_s*v_s)
        let i_ds_eq = i_ds
            - g_s.mul_add(
                -s_voltage,
                g_mb.mul_add(b_voltage, g_m.mul_add(g_voltage, g_ds * d_voltage)),
            );

        // Build pairs based on terminal configuration
        let mut pairs = Vec::new();

        // Drain current: -I_ds_eq - I_bd_eq
        if let Some(d) = self.d_idx() {
            let mut i_d = -i_ds_eq;
            if self.b_idx().is_some() {
                i_d -= ieq_bd;
            }
            pairs.push((d, i_d));
        }

        // Source current: +I_ds_eq - I_bs_eq
        if let Some(s) = self.s_idx() {
            let mut i_s = i_ds_eq;
            if self.b_idx().is_some() {
                i_s -= ieq_bs;
            }
            pairs.push((s, i_s));
        }

        // Gate current: ZERO (no DC current into gate - purely capacitive)
        if let Some(g) = self.g_idx() {
            pairs.push((g, Numeric::zero()));
        }

        // Bulk current: only junction diode companion currents
        if let Some(b) = self.b_idx() {
            let i_b = ieq_bd + ieq_bs;
            pairs.push((b, i_b));
        }

        Pairs::new(&pairs)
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
