use std::sync::Arc;

use super::super::*;
use crate::models::terminal_utils::match_three_terminal;
use crate::spot::*;

/// A structure representing a BJT.
#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub struct Bjt0Bundle {
    name: Arc<str>,
    base: Option<Variable>,
    collector: Option<Variable>,
    emitter: Option<Variable>,
    value: Bjt0Options,
}

/// An enum representing possible Bjt Ebers Moll options.
#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub struct Bjt0Options {
    pub(crate) is: Numeric,
    pub(crate) n: Numeric,
    pub(crate) beta: Numeric,
}

impl Default for Bjt0Options {
    fn default() -> Self {
        Self {
            is: 1e-14,
            n: 1.0,
            beta: 100.0,
        }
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

    /// Returns a reference to the triples representing matrix A.
    /// Implements the Ebers-Moll model for BJT
    pub fn triples(&self, x_vec: &[Numeric]) -> Triples<Numeric, 16> {
        use num::{One, Zero};

        // Get voltages at each terminal
        let v_base = self.b_idx().map_or_else(Numeric::zero, |idx| x_vec[idx]);
        let v_collector = self.c_idx().map_or_else(Numeric::zero, |idx| x_vec[idx]);
        let v_emitter = self.e_idx().map_or_else(Numeric::zero, |idx| x_vec[idx]);

        // Calculate junction voltages
        let v_be = v_base - v_emitter; // Base-Emitter voltage
        let v_bc = v_base - v_collector; // Base-Collector voltage

        // Ebers-Moll model parameters
        let is = self.value.is; // Saturation current
        let n = self.value.n; // Emission coefficient
        let beta = self.value.beta; // Current gain

        // Calculate diode conductances for BE and BC junctions
        // FIXME: Magic Numbers of specific types must come from SPOT since their type can change
        let g_be = if v_be > -100.0 {
            // Avoid numerical overflow
            (is * (Numeric::exp(v_be / (n * UT)) - Numeric::one())) / (n * UT)
        } else {
            Numeric::zero()
        };

        // FIXME: Magic Numbers of specific types must come from SPOT since their type can change
        let g_bc = if v_bc > -100.0 {
            // Avoid numerical overflow
            (is * (Numeric::exp(v_bc / (n * UT)) - Numeric::one())) / (n * UT)
        } else {
            Numeric::zero()
        };

        // Calculate transistor action components
        // FIXME: Magic Numbers of specific types must come from SPOT since their type can change
        let g_m = if v_be > -100.0 {
            (is * Numeric::exp(v_be / (n * UT))) / (n * UT) * beta
        } else {
            Numeric::zero()
        };

        // Use terminal_utils for clean terminal matching
        // FIXME: please make types for functions like this -> thats horrible to read and someone tryed to not use match here
        match_three_terminal(
            self.b_idx(),
            self.c_idx(),
            self.e_idx(),
            // All three terminals connected
            |b, c, e| {
                Triples::new(&[
                    // Base-Emitter diode conductance
                    (b, b, g_be),
                    (e, e, g_be),
                    (b, e, -g_be),
                    (e, b, -g_be),
                    // Base-Collector diode conductance
                    (b, b, g_bc),
                    (c, c, g_bc),
                    (b, c, -g_bc),
                    (c, b, -g_bc),
                    // Transistor action (current gain)
                    (c, b, g_m),
                    (b, c, -g_m),
                    // Collector-Emitter path
                    (c, e, -g_m),
                    (e, c, g_m),
                ])
            },
            // Base and Collector connected, Emitter grounded
            |b, c| {
                Triples::new(&[
                    (b, b, g_be + g_bc),
                    (c, c, g_bc),
                    (b, c, -g_bc),
                    (c, b, -g_bc - g_m),
                ])
            },
            // Base and Emitter connected, Collector grounded
            |b, e| Triples::new(&[(b, b, g_be), (e, e, g_be), (b, e, -g_be), (e, b, -g_be)]),
            // Collector and Emitter connected, Base grounded
            |c, e| Triples::new(&[(c, c, Numeric::zero()), (e, e, Numeric::zero())]),
            // Only Base connected
            |b| Triples::new(&[(b, b, Numeric::zero())]),
            // Only Collector connected
            |c| Triples::new(&[(c, c, Numeric::zero())]),
            // Only Emitter connected
            |e| Triples::new(&[(e, e, Numeric::zero())]),
            // No terminals connected
            || Triples::new(&[]),
        )
    }

    /// Returns a reference to the pairs representing vector b.
    /// Implements the Ebers-Moll model for BJT
    pub fn pairs(&self, x_vec: &[Numeric]) -> Pairs<Numeric, 3> {
        use num::{One, Zero};

        // Get voltages at each terminal
        let v_base = self.b_idx().map_or_else(Numeric::zero, |idx| x_vec[idx]);
        let v_collector = self.c_idx().map_or_else(Numeric::zero, |idx| x_vec[idx]);
        let v_emitter = self.e_idx().map_or_else(Numeric::zero, |idx| x_vec[idx]);

        // Calculate junction voltages
        let v_be = v_base - v_emitter; // Base-Emitter voltage
        let v_bc = v_base - v_collector; // Base-Collector voltage

        // Ebers-Moll model parameters
        let is = self.value.is; // Saturation current
        let n = self.value.n; // Emission coefficient
        let beta = self.value.beta; // Current gain

        // Calculate diode currents for BE and BC junctions
        // FIXME: Magic Numbers of specific types must come from SPOT since their type can change
        let i_be = if v_be > -100.0 {
            // Avoid numerical overflow
            is * (Numeric::exp(v_be / (n * UT)) - Numeric::one())
        } else {
            Numeric::zero()
        };

        // FIXME: Magic Numbers of specific types must come from SPOT since their type can change
        let i_bc = if v_bc > -100.0 {
            // Avoid numerical overflow
            is * (Numeric::exp(v_bc / (n * UT)) - Numeric::one())
        } else {
            Numeric::zero()
        };

        // Calculate transistor action current
        // FIXME: Magic Numbers of specific types must come from SPOT since their type can change
        let i_c = if v_be > -100.0 {
            is * Numeric::exp(v_be / (n * UT)) * beta
        } else {
            Numeric::zero()
        };

        // Use terminal_utils for clean terminal matching
        match_three_terminal(
            self.b_idx(),
            self.c_idx(),
            self.e_idx(),
            // All three terminals connected
            |b, c, e| {
                let collector_current = beta.mul_add(i_be, -i_bc);
                let base_current = i_be + i_bc - collector_current / beta;
                let emitter_current = i_be + collector_current / beta;

                Pairs::new(&[
                    (b, base_current),
                    (c, -collector_current),
                    (e, emitter_current),
                ])
            },
            // Base and Collector connected, Emitter grounded
            |b, c| {
                let i_b = i_be + i_bc - i_c / beta;
                let i_c = -i_bc - i_c;
                Pairs::new(&[(b, i_b), (c, i_c)])
            },
            // Base and Emitter connected, Collector grounded
            |b, e| {
                let i_b = i_be;
                let i_e = -i_be;
                Pairs::new(&[(b, i_b), (e, i_e)])
            },
            // Collector and Emitter connected, Base grounded
            |c, e| Pairs::new(&[(c, Numeric::zero()), (e, Numeric::zero())]),
            // Only Base connected
            |b| Pairs::new(&[(b, Numeric::zero())]),
            // Only Collector connected
            |c| Pairs::new(&[(c, Numeric::zero())]),
            // Only Emitter connected
            |e| Pairs::new(&[(e, Numeric::zero())]),
            // No terminals connected
            || Pairs::new(&[]),
        )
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
