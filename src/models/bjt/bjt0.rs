use std::sync::Arc;

use super::super::*;
use crate::models::terminal_utils::match_three_terminal;
use crate::spot::*;

/// Small-signal hybrid-π parameters for AC analysis
#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub struct BJTACParams {
    pub gm: Numeric,  // Transconductance
    pub gpi: Numeric, // Base-emitter conductance (1/r_π)
    pub go: Numeric,  // Output conductance (1/r_o)
}

/// A structure representing a BJT.
#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub struct Bjt0Bundle {
    name: Arc<str>,
    base: Option<Variable>,
    collector: Option<Variable>,
    emitter: Option<Variable>,
    value: Bjt0Options,
    ac_mode: Option<BJTACParams>, // Small-signal parameters (None = nonlinear mode)
}

/// An enum representing possible Bjt Ebers Moll options.
#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub struct Bjt0Options {
    pub(crate) is: Numeric,
    pub(crate) n: Numeric,
    pub(crate) beta: Numeric,
    pub(crate) early_voltage: Numeric, // Early voltage for output conductance
}

impl Default for Bjt0Options {
    fn default() -> Self {
        Self {
            is: 1e-14,
            n: 1.0,
            beta: 100.0,
            early_voltage: 100.0, // Default Early voltage
        }
    }
}

/// Conductance derivatives for the Ebers-Moll BJT model.
#[derive(Debug, Clone, Copy)]
struct BjtConductances {
    beta: Numeric,
    br: Numeric,
    gcc: Numeric,
    gec: Numeric,
}

impl BjtConductances {
    /// Full 3x3 derivative matrix when all terminals are connected.
    fn all(self, b: usize, c: usize, e: usize) -> Triples<Numeric, 16> {
        let (d_ib_dvb, d_ib_dvc, d_ib_dve) = self.ib_derivatives();
        let (d_ic_dvb, d_ic_dvc, d_ic_dve) = self.ic_derivatives();
        let (d_ie_dvb, d_ie_dvc, d_ie_dve) = self.ie_derivatives();
        Triples::new(&[
            (b, b, d_ib_dvb),
            (b, c, d_ib_dvc),
            (b, e, d_ib_dve),
            (c, b, d_ic_dvb),
            (c, c, d_ic_dvc),
            (c, e, d_ic_dve),
            (e, b, d_ie_dvb),
            (e, c, d_ie_dvc),
            (e, e, d_ie_dve),
        ])
    }

    /// Base/collector derivative block with the emitter grounded.
    fn first_second(self, b: usize, c: usize) -> Triples<Numeric, 16> {
        let (d_ib_dvb, d_ib_dvc, _) = self.ib_derivatives();
        let (d_ic_dvb, d_ic_dvc, _) = self.ic_derivatives();
        Triples::new(&[
            (b, b, d_ib_dvb),
            (b, c, d_ib_dvc),
            (c, b, d_ic_dvb),
            (c, c, d_ic_dvc),
        ])
    }

    /// Base/emitter derivative block with the collector grounded.
    fn first_third(self, b: usize, e: usize) -> Triples<Numeric, 16> {
        let d_ib_dvb = self.gcc / self.beta;
        let d_ib_dve = -self.gcc / self.beta;
        let d_ie_dvb = -self.gcc * (1.0 + 1.0 / self.beta);
        let d_ie_dve = self.gcc * (1.0 + 1.0 / self.beta);
        Triples::new(&[
            (b, b, d_ib_dvb),
            (b, e, d_ib_dve),
            (e, b, d_ie_dvb),
            (e, e, d_ie_dve),
        ])
    }

    fn ib_derivatives(self) -> (Numeric, Numeric, Numeric) {
        let d_dvb = self.gcc / self.beta + self.gec / self.br;
        let d_dvc = -self.gec / self.br;
        let d_dve = -self.gcc / self.beta;
        (d_dvb, d_dvc, d_dve)
    }

    fn ic_derivatives(self) -> (Numeric, Numeric, Numeric) {
        let d_dvb = f64::mul_add(self.gec, -(1.0 + 1.0 / self.br), self.gcc);
        let d_dvc = self.gec * (1.0 + 1.0 / self.br);
        let d_dve = -self.gcc;
        (d_dvb, d_dvc, d_dve)
    }

    fn ie_derivatives(self) -> (Numeric, Numeric, Numeric) {
        let d_dvb = f64::mul_add(-self.gcc, 1.0 + 1.0 / self.beta, self.gec);
        let d_dvc = -self.gec;
        let d_dve = self.gcc * (1.0 + 1.0 / self.beta);
        (d_dvb, d_dvc, d_dve)
    }
}

/// Small-signal conductances for the hybrid-π AC model.
#[derive(Debug, Clone, Copy)]
struct AcConductances {
    gpi: Numeric,
    go: Numeric,
    gm: Numeric,
}

impl AcConductances {
    /// Full small-signal matrix when all terminals are connected.
    fn all(self, b: usize, c: usize, e: usize) -> Triples<Numeric, 16> {
        let (gpi, go, gm) = (self.gpi, self.go, self.gm);
        Triples::new(&[
            // Base-emitter conductance
            (b, b, gpi),
            (e, e, gpi),
            (b, e, -gpi),
            (e, b, -gpi),
            // Collector-emitter output conductance
            (c, c, go),
            (e, e, go),
            (c, e, -go),
            (e, c, -go),
            // VCCS: gm * v_be from collector to emitter
            (c, b, gm),
            (c, e, -gm),
            (e, b, -gm),
            (e, e, gm),
        ])
    }

    /// Base/emitter block with the collector grounded.
    fn first_third(self, b: usize, e: usize) -> Triples<Numeric, 16> {
        Triples::new(&[
            (b, b, self.gpi),
            (e, e, self.gpi),
            (b, e, -self.gpi),
            (e, b, -self.gpi),
        ])
    }

    /// Base/collector block with the emitter grounded.
    fn first_second(self, b: usize, c: usize) -> Triples<Numeric, 16> {
        // VCCS with emitter at ground
        Triples::new(&[(b, b, self.gpi), (c, c, self.go), (c, b, self.gm)])
    }
}

impl Bjt0Bundle {
    pub fn new(
        name: Arc<str>,
        base: Option<Variable>,
        collector: Option<Variable>,
        emitter: Option<Variable>,
        value: Option<Bjt0Options>,
    ) -> Self {
        let value = value.unwrap_or_default();

        Self {
            name,
            base,
            collector,
            emitter,
            value,
            ac_mode: None,
        }
    }

    // Accessors for testing and external use
    pub const fn base(&self) -> Option<&Variable> {
        self.base.as_ref()
    }
    pub const fn collector(&self) -> Option<&Variable> {
        self.collector.as_ref()
    }
    pub const fn emitter(&self) -> Option<&Variable> {
        self.emitter.as_ref()
    }
    pub const fn options(&self) -> &Bjt0Options {
        &self.value
    }

    /// Returns the name of the diode bundle.
    pub fn name(&self) -> Arc<str> {
        self.name.clone()
    }

    /// Set small-signal AC mode parameters
    pub fn set_ac_mode(&mut self, params: BJTACParams) {
        self.ac_mode = Some(params);
    }

    /// Clear AC mode, returning to nonlinear operation
    pub fn clear_ac_mode(&mut self) {
        self.ac_mode = None;
    }

    /// Check if the BJT is in AC mode
    pub fn is_in_ac_mode(&self) -> bool {
        self.ac_mode.is_some()
    }

    /// Compute small-signal hybrid-π parameters at operating point
    pub fn small_signal_params(
        &self,
        _v_be: Numeric,
        _v_ce: Numeric,
        i_c: Numeric,
        i_b: Numeric,
    ) -> BJTACParams {
        const VT: Numeric = 0.026; // Thermal voltage

        let gm = i_c / VT;
        let gpi = i_b / VT; // or gm / beta
        let go = if self.value.early_voltage > 0.0 {
            i_c / self.value.early_voltage
        } else {
            1e-6 // Default small output conductance
        };

        BJTACParams { gm, gpi, go }
    }

    /// Returns NR Jacobian stamps for a simplified Ebers-Moll NPN BJT.
    pub fn triples(&self, x_vec: &[Numeric]) -> Triples<Numeric, 16> {
        // Check for AC mode first
        if let Some(params) = &self.ac_mode {
            return self.ac_triples(params);
        }

        // Nonlinear mode: existing Ebers-Moll implementation
        use num::Zero;

        let v_base = self.b_idx().map_or_else(Numeric::zero, |idx| x_vec[idx]);
        let v_collector = self.c_idx().map_or_else(Numeric::zero, |idx| x_vec[idx]);
        let v_emitter = self.e_idx().map_or_else(Numeric::zero, |idx| x_vec[idx]);

        let v_be = v_base - v_emitter;
        let v_bc = v_base - v_collector;

        let is = self.value.is;
        let n = self.value.n;
        let beta = self.value.beta;
        let vt = n * UT;

        let (g_be, g_bc) = {
            let gbe = if v_be > crate::spot::BJT_MIN_JUNCTION_VOLTAGE {
                is * Numeric::exp((v_be / vt).min(40.0)) / vt
            } else {
                is / vt
            };
            let gbc = if v_bc > crate::spot::BJT_MIN_JUNCTION_VOLTAGE {
                is * Numeric::exp((v_bc / vt).min(40.0)) / vt
            } else {
                is / vt
            };
            (gbe, gbc)
        };
        // FIXME: Dead code left by a previous implementation. These values are
        // never read and must be removed instead of covered by mutation tests.
        let _g_m = beta * g_be;
        let _g_mr = beta * g_bc; // reverse beta = beta for simplicity

        // KCL with currents into nodes:
        // Ib = Ibe/beta? No, use simple: Ib = Ibe + Ibc, Ic = beta*Ibe - (1+beta)*Ibc?
        // Use standard: Icc=Is(exp(Vbe/Vt)-1), Iec=Is(exp(Vbc/Vt)-1)
        // Ib = Icc/beta + Iec/beta_r, Ic = Icc - Iec*(1+1/beta_r), Ie = -Icc*(1+1/beta) + Iec
        // with beta_r=1
        let br = 1.0;
        let gcc = g_be; // dIcc/dVbe
        let gec = g_bc; // dIec/dVbc
        let cond = BjtConductances { beta, br, gcc, gec };

        match_three_terminal(self.b_idx(), self.c_idx(), self.e_idx())
            .all(move |b, c, e| {
                // Ib = Icc/beta + Iec/br
                // Ic = Icc - Iec*(1+1/br)
                // Ie = -Icc*(1+1/beta) + Iec
                cond.all(b, c, e)
            })
            .first_second(move |b, c| cond.first_second(b, c))
            .first_third(move |b, e| cond.first_third(b, e))
            .second_third(move |c, e| {
                Triples::new(&[(c, c, Numeric::zero()), (e, e, Numeric::zero())])
            })
            .first_only(move |b| Triples::new(&[(b, b, Numeric::zero())]))
            .second_only(move |c| Triples::new(&[(c, c, Numeric::zero())]))
            .third_only(move |e| Triples::new(&[(e, e, Numeric::zero())]))
            .none(move || Triples::new(&[]))
            .build()
    }

    /// Returns AC small-signal triples for hybrid-π model.
    ///
    /// The hybrid-π model consists of:
    /// - Base-emitter conductance `gpi`
    /// - Output conductance `go` between collector and emitter
    /// - Voltage-controlled current source `gm * v_be` from collector to emitter
    fn ac_triples(&self, params: &BJTACParams) -> Triples<Numeric, 16> {
        // Copy parameters to avoid lifetime issues with closures
        let ac = AcConductances {
            gpi: params.gpi,
            go: params.go,
            gm: params.gm,
        };

        match_three_terminal(self.b_idx(), self.c_idx(), self.e_idx())
            .all(move |b, c, e| {
                // Base-emitter, output, and VCCS conductances
                ac.all(b, c, e)
            })
            .first_second(move |b, c| ac.first_second(b, c))
            .first_third(move |b, e| ac.first_third(b, e))
            .second_third(move |c, e| {
                // Collector and emitter connected, base grounded
                Triples::new(&[(c, c, ac.go), (e, e, ac.go), (c, e, -ac.go), (e, c, -ac.go)])
            })
            .first_only(move |b| Triples::new(&[(b, b, ac.gpi)]))
            .second_only(move |c| Triples::new(&[(c, c, ac.go)]))
            .third_only(move |e| Triples::new(&[(e, e, ac.gpi + ac.go)]))
            .none(move || Triples::new(&[]))
            .build()
    }

    /// Returns Newton-Raphson RHS companion current sources for the Ebers-Moll BJT.
    /// Uses Ieq = I(v) - G(v)*v for each nonlinear element.
    pub fn pairs(&self, x_vec: &[Numeric]) -> Pairs<Numeric, 3> {
        use num::{One, Zero};

        let v_base = self.b_idx().map_or_else(Numeric::zero, |idx| x_vec[idx]);
        let v_collector = self.c_idx().map_or_else(Numeric::zero, |idx| x_vec[idx]);
        let v_emitter = self.e_idx().map_or_else(Numeric::zero, |idx| x_vec[idx]);

        let v_be = v_base - v_emitter;
        let v_bc = v_base - v_collector;

        let is = self.value.is;
        let n = self.value.n;
        let beta = self.value.beta;
        let vt = n * UT;

        let (i_be, g_be) = if v_be > crate::spot::BJT_MIN_JUNCTION_VOLTAGE {
            let e = Numeric::exp((v_be / vt).min(40.0));
            (is * (e - Numeric::one()), is * e / vt)
        } else {
            (Numeric::zero(), is / vt)
        };
        let (i_bc, g_bc) = if v_bc > crate::spot::BJT_MIN_JUNCTION_VOLTAGE {
            let e = Numeric::exp((v_bc / vt).min(40.0));
            (is * (e - Numeric::one()), is * e / vt)
        } else {
            (Numeric::zero(), is / vt)
        };
        // Forward transport current Ic_t = beta * Ibe; simplified Ebers-Moll
        let i_ct = beta * i_be;
        let g_m = beta * g_be;

        // NR equivalent currents: Ieq = I - G*V
        let ieq_be = f64::mul_add(g_be, -v_be, i_be);
        let ieq_bc = f64::mul_add(g_bc, -v_bc, i_bc);
        let ieq_ct = g_m.mul_add(-v_be, i_ct);

        // Terminal currents (into device nodes): Ib = Ibe+Ibc, Ic = -beta*Ibe+Ibc, Ie = -Ibe+beta*Ibe-Ibc
        // NR RHS contribution is -Ieq for KCL form A*x=b => b += -(I - Gv) = -Ieq
        let b_be = -ieq_be;
        let b_bc = -ieq_bc;
        let b_ct = -ieq_ct;

        match_three_terminal(self.b_idx(), self.c_idx(), self.e_idx())
            .all(move |b, c, e| {
                Pairs::new(&[(b, b_be + b_bc), (c, -b_bc - b_ct), (e, -b_be + b_ct)])
            })
            .first_second(move |b, c| Pairs::new(&[(b, b_be + b_bc), (c, -b_bc - b_ct)]))
            .first_third(move |b, e| Pairs::new(&[(b, b_be), (e, -b_be)]))
            .second_third(move |c, e| Pairs::new(&[(c, Numeric::zero()), (e, Numeric::zero())]))
            .first_only(move |b| Pairs::new(&[(b, Numeric::zero())]))
            .second_only(move |c| Pairs::new(&[(c, Numeric::zero())]))
            .third_only(move |e| Pairs::new(&[(e, Numeric::zero())]))
            .none(move || Pairs::new(&[]))
            .build()
    }

    pub fn b_idx(&self) -> Option<usize> {
        self.base.as_ref().map(|v| v.idx())
    }

    pub fn c_idx(&self) -> Option<usize> {
        self.collector.as_ref().map(|v| v.idx())
    }

    pub fn e_idx(&self) -> Option<usize> {
        self.emitter.as_ref().map(|v| v.idx())
    }

    /// Returns the indices for the triples representing matrix A.
    /// Used for building the Jacobian matrix.
    pub fn triple_idx(&self) -> Option<TripleIdx<12>> {
        let b_idx = self.b_idx();
        let c_idx = self.c_idx();
        let e_idx = self.e_idx();

        match (b_idx, c_idx, e_idx) {
            // All three terminals connected - full BJT model
            (Some(b), Some(c), Some(e)) => Some(TripleIdx::new(&[
                (b, b),
                (e, e),
                (b, e),
                (e, b), // BE diode
                (b, b),
                (c, c),
                (b, c),
                (c, b), // BC diode
                (c, b),
                (b, c), // Transistor action
                (c, e),
                (e, c), // CE path
            ])),

            // Base and Collector connected, Emitter grounded
            (Some(b), Some(c), None) => Some(TripleIdx::new(&[(b, b), (c, c), (b, c), (c, b)])),

            // Base and Emitter connected, Collector grounded
            (Some(b), None, Some(e)) => Some(TripleIdx::new(&[(b, b), (e, e), (b, e), (e, b)])),

            // Collector and Emitter connected, Base grounded
            (None, Some(c), Some(e)) => Some(TripleIdx::new(&[(c, c), (e, e)])),

            // Only one terminal connected
            (Some(b), None, None) => Some(TripleIdx::new(&[(b, b)])),
            (None, Some(c), None) => Some(TripleIdx::new(&[(c, c)])),
            (None, None, Some(e)) => Some(TripleIdx::new(&[(e, e)])),

            // No terminals connected
            (None, None, None) => None,
        }
    }
}
