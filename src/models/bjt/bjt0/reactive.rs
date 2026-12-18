//! Reactive MNA contributions of the Ebers-Moll BJT: the small-signal AC
//! model.
//!
//! The frequency-independent part (gm, gpi, go) is stamped once per
//! sweep; the junction capacitances are stamped per frequency as
//! susceptances ([`Bjt0Bundle::ac_reactive_triples`]).

use super::*;

impl Bjt0Bundle {
    /// Set small-signal AC mode parameters
    pub const fn set_ac_mode(&mut self, params: BJTACParams) {
        self.ac_mode = Some(params);
    }

    /// Clear AC mode, returning to nonlinear operation
    pub const fn clear_ac_mode(&mut self) {
        self.ac_mode = None;
    }

    /// Check if the BJT is in AC mode
    pub const fn is_in_ac_mode(&self) -> bool {
        self.ac_mode.is_some()
    }

    /// Compute small-signal hybrid-π parameters at operating point.
    ///
    /// The simplified hybrid-π model derives parameters from currents;
    /// `vt` is the thermal voltage of the circuit temperature.
    pub fn small_signal_params(
        &self,
        v_ce: Numeric,
        i_c: Numeric,
        i_b: Numeric,
        vt: Numeric,
    ) -> BJTACParams {
        let gm = i_c / vt;
        let gpi = i_b / vt; // or gm / beta

        // Use forward Early voltage for normal operation (V_ce > 0)
        // Use reverse Early voltage for inverse operation (V_ce < 0)
        let early_v = if v_ce >= Numeric::zero() {
            self.value.early_voltage
        } else {
            self.value.var
        };

        let go = if early_v > Numeric::zero() {
            i_c.abs() / early_v
        } else {
            Numeric::from(1e-6) // Default small output conductance
        };

        BJTACParams {
            gm,
            gpi,
            go,
            ..BJTACParams::default()
        }
    }

    /// Small-signal AC parameters at the operating point.
    pub fn ac_params(&self, v_be: Numeric, v_ce: Numeric, temp: Numeric) -> BJTACParams {
        let options = self.options();
        let vt = KB * temp / ELE_CHRG;
        let vte = options.n * vt;
        let i_be = options.is
            * (Numeric::exp((v_be / vte).min(MAX_JUNCTION_EXPONENT)) - Numeric::one());
        let i_c = options.beta * i_be;
        let i_b = i_be / options.beta;
        let params = self.small_signal_params(v_ce, i_c, i_b, vt);

        // Depletion capacitances at each junction plus the diffusion
        // capacitance of the forward transit time.
        let c_be = junction_capacitance(options.cje, options.vje, options.mje, v_be)
            + options.tf.map_or_else(Numeric::zero, |tf| tf * params.gm);
        let c_bc = junction_capacitance(options.cjc, options.vjc, options.mjc, v_be - v_ce);
        BJTACParams {
            c_be,
            c_bc,
            ..params
        }
    }

    /// Returns AC small-signal triples for hybrid-π model.
    ///
    /// The hybrid-π model consists of:
    /// - Base-emitter conductance `gpi`
    /// - Output conductance `go` between collector and emitter
    /// - Voltage-controlled current source `gm * v_be` from collector to emitter
    pub(super) fn ac_triples(&self, params: &BJTACParams) -> Triples<Numeric, 16> {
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
}

impl Bjt0Bundle {
    /// Reactive AC stamps: the junction susceptances `jωC` at the operating
    /// point stored in AC mode.
    pub fn ac_reactive_triples(&self, freq: Numeric) -> Triples<ComplexNumeric, 16> {
        let params = self.ac_mode.clone().unwrap_or_default();
        let omega = 2.0 * NUMERIC_PI * freq;
        let susceptance = |c: Numeric| Complex::new(Numeric::zero(), omega * c);

        let mut entries = Vec::new();
        Self::push_admittance(
            &mut entries,
            self.b_idx(),
            self.e_idx(),
            susceptance(params.c_be),
        );
        Self::push_admittance(
            &mut entries,
            self.b_idx(),
            self.c_idx(),
            susceptance(params.c_bc),
        );
        Triples::new(&entries)
    }

    /// Adds an admittance between two nodes, accumulating repeated entries.
    fn push_admittance(
        entries: &mut Vec<(usize, usize, ComplexNumeric)>,
        node_a: Option<usize>,
        node_b: Option<usize>,
        value: ComplexNumeric,
    ) {
        match (node_a, node_b) {
            (Some(a), Some(b)) => {
                accumulate(entries, a, a, value);
                accumulate(entries, b, b, value);
                accumulate(entries, a, b, -value);
                accumulate(entries, b, a, -value);
            }
            (Some(a), None) => accumulate(entries, a, a, value),
            (None, Some(b)) => accumulate(entries, b, b, value),
            (None, None) => {}
        }
    }
}

/// Adds `value` to the entry at `(row, col)`, appending it when new.
fn accumulate(
    entries: &mut Vec<(usize, usize, ComplexNumeric)>,
    row: usize,
    col: usize,
    value: ComplexNumeric,
) {
    match entries.iter_mut().find(|(r, c, _)| *r == row && *c == col) {
        Some(entry) => entry.2 += value,
        None => entries.push((row, col, value)),
    }
}

/// Junction depletion capacitance at `v_junction` (0 without a zero-bias value).
fn junction_capacitance(cj0: Option<Numeric>, vj: Numeric, m: Numeric, v_junction: Numeric) -> Numeric {
    cj0.map_or_else(Numeric::zero, |cj0| {
        let v_limited = v_junction.min(vj * 0.9);
        cj0 / Numeric::powf(1.0 - v_limited / vj, m)
    })
}
