//! Reactive MNA contributions of the Ebers-Moll BJT: the small-signal AC
//! model.
//!
//! The AC stamp is frequency-independent today (gm, gpi, go); junction
//! capacitances are tracked in docs/todo.md.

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

        BJTACParams { gm, gpi, go }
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
        self.small_signal_params(v_ce, i_c, i_b, vt)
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
