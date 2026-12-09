use std::sync::Arc;

use num::{Complex, Zero};

use super::super::*;
use crate::models::terminal_utils::match_two_terminal;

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
    options: Mos0Options,
    ac_mode: Option<MOSFETACParams>, // Small-signal parameters (None = nonlinear mode)
}

/// An enum representing possible Mosfet MOS0 options.
#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub struct Mos0Options {
    /// Vt0 threshold Voltage
    pub vt0: Numeric,
    /// Transconductance
    pub kp: Numeric,
}

impl Mos0Options {
    /// Create new MOSFET options with custom parameters
    pub const fn new(kp: Numeric, vt0: Numeric) -> Self {
        Self { kp, vt0 }
    }
}

impl Default for Mos0Options {
    fn default() -> Self {
        Self {
            vt0: 0.43,
            kp: 118e-6,
        }
    }
}

impl Mos0Bundle {
    pub fn new(
        name: Arc<str>,
        gate: Option<Variable>,
        drain: Option<Variable>,
        source: Option<Variable>,
        options: Option<Mos0Options>,
    ) -> Self {
        Self {
            name,
            gate,
            drain,
            source,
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

    /// Returns the options
    pub const fn options(&self) -> &Mos0Options {
        &self.options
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
        _: Numeric,
        i_d: Numeric,
    ) -> MOSFETACParams {
        let v_overdrive = v_gs - self.options.vt0;

        // In saturation: g_m = 2*I_D / (V_GS - V_th)
        let gm = if v_overdrive > 0.01 {
            2.0 * i_d / v_overdrive
        } else {
            1e-6 // Cutoff or weak inversion
        };

        // Output conductance (channel length modulation)
        // Note: Mos0Options doesn't have lambda, so we use a simplified model
        let gds = if v_ds > 0.0 {
            // Simplified: gds ≈ gm / 100 (typical output resistance)
            gm / 100.0
        } else {
            1e-6
        };

        // Body effect (simplified, can be enhanced)
        let gmb = 1e-6; // Typically 0.1-0.3 * gm

        MOSFETACParams { gm, gds, gmb }
    }

    /// Returns a reference to the triples representing matrix A.
    pub fn triples(&self, x_vec: &[Numeric]) -> Triples<Numeric, 4> {
        // Check AC mode first
        if let Some(params) = &self.ac_mode {
            // AC mode: small-signal model with gds and VCCS (gm)
            // I_ds = gds * V_ds + gm * V_gs
            return self.ac_triples_numeric(params);
        }

        // Nonlinear mode: existing implementation
        let kp = self.options.kp;
        let vt0 = self.options.vt0;
        let g_voltage = self.g_idx().map_or_else(Numeric::zero, |idx| x_vec[idx]);
        let s_voltage = self.s_idx().map_or_else(Numeric::zero, |idx| x_vec[idx]);
        let v_gs = g_voltage - s_voltage;
        let v_gs_eff = v_gs - vt0;

        let g0 = kp * v_gs_eff * v_gs_eff;

        // Use terminal_utils for clean terminal matching
        match_two_terminal(
            self.d_idx(),
            self.s_idx(),
            |d, s| Triples::new(&[(d, d, g0), (s, s, g0), (d, s, -g0), (s, d, -g0)]),
            |d| Triples::new(&[(d, d, g0)]),
            |s| Triples::new(&[(s, s, g0)]),
            || Triples::new(&[]),
        )
    }

    /// Returns AC triples for small-signal analysis (Numeric version).
    /// Models the MOSFET as:
    /// - Drain-source conductance gds
    /// - VCCS from gate-source to drain-source with transconductance gm
    fn ac_triples_numeric(&self, params: &MOSFETACParams) -> Triples<Numeric, 4> {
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
    pub fn pairs(&self, x_vec: &[Numeric]) -> Pairs<Numeric, 2> {
        let kp = self.options.kp;
        let vt0 = self.options.vt0;
        let g_voltage = self.g_idx().map_or_else(Numeric::zero, |idx| x_vec[idx]);
        let s_voltage = self.s_idx().map_or_else(Numeric::zero, |idx| x_vec[idx]);
        let v_gs = g_voltage - s_voltage;
        let v_gs_eff = v_gs - vt0;
        let i_ds = kp * v_gs_eff;

        // Use terminal_utils for clean terminal matching
        match_two_terminal(
            self.d_idx(),
            self.s_idx(),
            |d, s| Pairs::new(&[(d, i_ds), (s, -i_ds)]),
            |d| Pairs::new(&[(d, i_ds)]),
            |s| Pairs::new(&[(s, -i_ds)]),
            || Pairs::new(&[]),
        )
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
}
