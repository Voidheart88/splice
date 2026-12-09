/// The Diode Module. As every module this module encapsulates everything regarding a diode bundle
/// This includes parsing from various formats as well as the conductance-behaviour.
pub(crate) mod serde;
pub(crate) mod spice;

use std::sync::Arc;

use num::{One, Zero};

use super::*;
use crate::frontends::spice::ModelParams;
use crate::models::terminal_utils::match_two_terminal;
use crate::spot::*;

/// A structure representing a Diode with all their options.
#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub struct DiodeBundle {
    name: Arc<str>,
    anode: Option<Variable>,
    cathode: Option<Variable>,
    value: DiodeOptions,
    ac_mode: Option<Numeric>, // Small-signal conductance (None = nonlinear mode)
    model_name: Option<Arc<str>>,
}

/// An struct representing possible Diode options.
#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub struct DiodeOptions {
    pub is: Numeric,
    pub n: Numeric,
    pub rs: Option<Numeric>,
}

impl Default for DiodeOptions {
    fn default() -> Self {
        Self {
            is: 1e-14,
            n: 1.0,
            rs: None,
        }
    }
}

/// Symmetric conductance pattern between two terminals.
fn conductance_triples(a: usize, c: usize, g: Numeric) -> Triples<Numeric, 4> {
    Triples::new(&[(a, a, g), (c, c, g), (a, c, -g), (c, a, -g)])
}

/// Maximum exponential argument for the junction law.
/// exp(40) ≈ 2.4e17 stays finite in f64, so currents and conductances never overflow.
const EXP_ARG_LIMIT: Numeric = 40.0;

/// Exponential with linear extension beyond `EXP_ARG_LIMIT`.
///
/// Prevents `exp` overflow during Newton iterations when a trial voltage is far
/// from the solution (cf. junction voltage limiting in SPICE). The function is
/// continuous and monotonically increasing, so Newton still sees a valid
/// (finite) current/conductance pair.
fn limited_exp(arg: Numeric) -> Numeric {
    if arg > EXP_ARG_LIMIT {
        let e = Numeric::exp(EXP_ARG_LIMIT);
        e.mul_add(arg - EXP_ARG_LIMIT, e)
    } else {
        Numeric::exp(arg)
    }
}

/// Symmetric conductance index pattern between two terminals.
fn conductance_idx(a: usize, c: usize) -> TripleIdx<4> {
    TripleIdx::new(&[(a, a), (c, c), (a, c), (c, a)])
}

impl DiodeBundle {
    /// Creates a new `DiodeBundle` object.
    ///
    /// # Arguments
    ///
    /// * `name` - The name of the diode bundle.
    /// * `node0` - The name of the first node.
    /// * `node1` - The name of the second node.
    /// * `a` - The triples representing matrix A.
    /// * `b` - The pairs representing vector b.
    /// * `value` - The value of the diode.
    ///
    /// # Returns
    ///
    /// A new `DiodeBundle` object.
    ///
    /// # Arguments
    ///
    /// * `name` - The name of the diode bundle.
    /// * `anode` - The name of the first node.
    /// * `cathode` - The name of the second node.
    /// * `value` - The value of the diode.
    /// * `model_name` - Optional model name from `.model` directive.
    ///
    /// # Returns
    ///
    /// A new `DiodeBundle` object.
    pub fn new(
        name: Arc<str>,
        anode: Option<Variable>,
        cathode: Option<Variable>,
        value: Option<DiodeOptions>,
        model_name: Option<Arc<str>>,
    ) -> Self {
        let value = value.unwrap_or_default();

        Self {
            name,
            anode,
            cathode,
            value,
            ac_mode: None,
            model_name,
        }
    }

    /// Returns the name of the diode bundle.
    pub fn name(&self) -> Arc<str> {
        self.name.clone()
    }

    /// Set small-signal AC mode with given conductance.
    pub fn set_ac_mode(&mut self, g: Numeric) {
        self.ac_mode = Some(g);
    }

    /// Clear AC mode, returning to nonlinear DC mode.
    pub fn clear_ac_mode(&mut self) {
        self.ac_mode = None;
    }

    /// Check if diode is in AC small-signal mode.
    pub fn is_in_ac_mode(&self) -> bool {
        self.ac_mode.is_some()
    }

    /// Compute small-signal conductance at operating point.
    ///
    /// Small-signal conductance g_d = dI/dV at the operating point.
    /// For a diode: g_d = (I_S / (n * V_T)) * exp(V_D / (n * V_T))
    /// In forward bias: g_d ≈ I_D / V_T
    /// In reverse bias: g_d ≈ I_S / V_T (very small)
    ///
    /// # Arguments
    ///
    /// * `i_d` - Diode current (A); the voltage argument is kept for API stability
    ///
    /// # Returns
    ///
    /// Small-signal conductance in Siemens
    pub fn small_signal_conductance(&self, _: Numeric, i_d: Numeric) -> Numeric {
        if i_d > Numeric::from(1e-12) {
            // Forward bias: g_d = I_D / V_T
            i_d / UT
        } else {
            // Reverse bias: use saturation current derivative
            self.value.is / UT
        }
    }

    /// Returns a reference to the triples representing matrix A.
    pub fn triples(&self, x_vec: &[Numeric]) -> Triples<Numeric, 4> {
        // Check AC mode first
        if let Some(g) = self.ac_mode {
            // AC mode: just a conductance
            return match_two_terminal(
                self.a_idx(),
                self.c_idx(),
                |a_idx, c_idx| conductance_triples(a_idx, c_idx, g),
                |a_idx| Triples::new(&[(a_idx, a_idx, g)]),
                |c_idx| Triples::new(&[(c_idx, c_idx, g)]),
                || Triples::new(&[]),
            );
        }

        // Nonlinear mode: existing implementation
        let a_voltage = self.a_idx().map_or_else(Numeric::zero, |idx| x_vec[idx]);
        let c_voltage = self.c_idx().map_or_else(Numeric::zero, |idx| x_vec[idx]);
        let v_diode = a_voltage - c_voltage;

        // Conductance of this diode - Schokley equation (overflow-safe exponential)
        let exp_v = limited_exp(v_diode / (self.value.n * UT));
        let cond = (self.value.is * (exp_v - Numeric::one())) / (self.value.n * UT);

        // Use terminal_utils for clean terminal matching
        match_two_terminal(
            self.a_idx(),
            self.c_idx(),
            |a_idx, c_idx| conductance_triples(a_idx, c_idx, cond),
            |a_idx| {
                // Only anode connected
                Triples::new(&[(a_idx, a_idx, cond)])
            },
            |c_idx| {
                // Only cathode connected
                Triples::new(&[(c_idx, c_idx, cond)])
            },
            || {
                // No terminals connected
                Triples::new(&[])
            },
        )
    }

    /// Returns a reference to the triples representing matrix A.
    pub fn triple_idx(&self) -> Option<TripleIdx<4>> {
        match_two_terminal(
            self.a_idx(),
            self.c_idx(),
            |a_idx, c_idx| Some(conductance_idx(a_idx, c_idx)),
            |a_idx| Some(TripleIdx::new(&[(a_idx, a_idx)])),
            |c_idx| Some(TripleIdx::new(&[(c_idx, c_idx)])),
            || None,
        )
    }

    /// Returns a reference to the pairs representing vector b.
    pub fn pairs(&self, x_vec: &[Numeric]) -> Pairs<Numeric, 2> {
        let a_voltage = self.a_idx().map_or_else(Numeric::zero, |idx| x_vec[idx]);
        let c_voltage = self.c_idx().map_or_else(Numeric::zero, |idx| x_vec[idx]);
        let v_diode = a_voltage - c_voltage;

        // Conductance of this diode - Schokley equation (overflow-safe exponential)
        let exp_v = limited_exp(v_diode / (self.value.n * UT));
        let cond = (self.value.is * (exp_v - Numeric::one())) / (self.value.n * UT);

        let ca = self
            .value
            .is
            .mul_add(-(exp_v - Numeric::one()), cond * v_diode);
        let cc = self
            .value
            .is
            .mul_add(-(exp_v - Numeric::one()), -cond * v_diode);

        // Use terminal_utils for clean terminal matching
        match_two_terminal(
            self.a_idx(),
            self.c_idx(),
            |a_idx, c_idx| Pairs::new(&[(a_idx, ca), (c_idx, cc)]),
            |a_idx| Pairs::new(&[(a_idx, ca)]),
            |c_idx| Pairs::new(&[(c_idx, cc)]),
            || Pairs::new(&[]),
        )
    }

    pub fn a_idx(&self) -> Option<usize> {
        self.anode.as_ref().map(|v| v.idx())
    }

    pub fn c_idx(&self) -> Option<usize> {
        self.cathode.as_ref().map(|v| v.idx())
    }

    /// Returns the anode variable
    pub const fn anode(&self) -> Option<&Variable> {
        self.anode.as_ref()
    }

    /// Returns the cathode variable
    pub const fn cathode(&self) -> Option<&Variable> {
        self.cathode.as_ref()
    }

    /// Returns the diode options
    pub const fn options(&self) -> &DiodeOptions {
        &self.value
    }

    /// Returns the model name if a `.model` directive was found
    pub fn model_name(&self) -> Option<&Arc<str>> {
        self.model_name.as_ref()
    }

    /// Resolve model parameters from the model registry.
    /// If a model name is set and found in the registry, overrides `value.is` and `value.n`.
    /// Called once during simulation setup, NOT inside `triples()` (performance critical path).
    pub fn resolve_model(&mut self, model_registry: &HashMap<String, ModelParams>) {
        if let Some(model_name) = &self.model_name
            && let Some(model_params) = model_registry.get(model_name.as_ref())
        {
            self.value.is = model_params.is;
            self.value.n = model_params.n;
        }
    }
}

#[cfg(test)]
mod tests;
