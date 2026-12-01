use std::sync::Arc;

use num::Zero;

use super::super::*;
use crate::models::terminal_utils::match_two_terminal;

/// A structure representing a Mos0 Mosfet.
#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub struct Mos0Bundle {
    name: Arc<str>,
    gate: Option<Variable>,
    drain: Option<Variable>,
    source: Option<Variable>,
    options: Mos0Options,
}

/// An enum representing possible Mosfet MOS0 options.
#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub struct Mos0Options {
    /// Vt0 threshold Voltage
    vt0: Numeric,
    /// Tranceconductance
    kp: Numeric,
}

impl Mos0Options {
    /// Create new MOSFET options with custom parameters
    pub fn new(kp: Numeric, vt0: Numeric) -> Self {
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
    ) -> Mos0Bundle {
        Mos0Bundle {
            name,
            gate,
            drain,
            source,
            options: options.unwrap_or_default(),
        }
    }

    /// Returns the name of the MOSFET bundle.
    pub fn name(&self) -> Arc<str> {
        self.name.clone()
    }

    /// Returns the gate terminal
    pub fn gate(&self) -> Option<&Variable> {
        self.gate.as_ref()
    }

    /// Returns the drain terminal
    pub fn drain(&self) -> Option<&Variable> {
        self.drain.as_ref()
    }

    /// Returns the source terminal
    pub fn source(&self) -> Option<&Variable> {
        self.source.as_ref()
    }

    /// Returns the options
    pub fn options(&self) -> &Mos0Options {
        &self.options
    }

    /// Returns a reference to the triples representing matrix A.
    pub fn triples(&self, x_vec: &[Numeric]) -> Triples<Numeric, 4> {
        let kp = self.options.kp;
        let vt0 = self.options.vt0;
        let g_voltage = match self.g_idx() {
            Some(idx) => x_vec[idx],
            None => Numeric::zero(),
        };
        let s_voltage = match self.s_idx() {
            Some(idx) => x_vec[idx],
            None => Numeric::zero(),
        };
        let v_gs = g_voltage - s_voltage;
        let v_gs_eff = v_gs - vt0;

        let g0 = kp * v_gs_eff * v_gs_eff;

        // Use terminal_utils for clean terminal matching
        match_two_terminal(
            self.d_idx(),
            self.s_idx(),
            |d, s| {
                Triples::new(&[
                    (d, d, g0),
                    (s, s, g0),
                    (d, s, -g0),
                    (s, d, -g0),
                ])
            },
            |d| Triples::new(&[(d, d, g0)]),
            |s| Triples::new(&[(s, s, g0)]),
            || Triples::new(&[]),
        )
    }

    /// Returns a reference to the triples representing matrix A.
    pub fn triple_idx(&self) -> Option<TripleIdx<4>> {
        match_two_terminal(
            self.d_idx(),
            self.s_idx(),
            |d, s| {
                Some(TripleIdx::new(&[
                    (d, d),
                    (s, s),
                    (d, s),
                    (s, d),
                ]))
            },
            |d| Some(TripleIdx::new(&[(d, d)])),
            |s| Some(TripleIdx::new(&[(s, s)])),
            || Some(TripleIdx::new(&[])),
        )
    }

    /// Returns a reference to the pairs representing vector b.
    pub fn pairs(&self, x_vec: &[Numeric]) -> Pairs<Numeric, 2> {
        let kp = self.options.kp;
        let vt0 = self.options.vt0;
        let g_voltage = match self.g_idx() {
            Some(idx) => x_vec[idx],
            None => Numeric::zero(),
        };
        let s_voltage = match self.s_idx() {
            Some(idx) => x_vec[idx],
            None => Numeric::zero(),
        };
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
