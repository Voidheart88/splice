//! Extended BJT model (placeholder for future Gummel‑Poon implementation).
//! Currently forwards all calculations to the simple `Bjt0Bundle` implementation,
//! providing a compatible API while allowing later extensions.
// FIXME: Model is only a placeholder!

use super::super::*; // bring common types (`Variable`, `Numeric`, `Triples`, `Pairs`, etc.)
use crate::spot::*;
use std::sync::Arc; // for UT constant

/// Options for the extended BJT model. At the moment they are identical to `Bjt0Options`
/// but can be extended with additional parameters (Early voltage, base resistance, ...).
#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub struct Bjt1Options {
    pub is: Numeric,   // Saturation current
    pub n: Numeric,    // Emission coefficient
    pub beta: Numeric, // Forward current gain
    pub va: Numeric,   // Early voltage
}
impl Default for Bjt1Options {
    fn default() -> Self {
        Self {
            is: 1e-14,
            n: 1.0,
            beta: 100.0,
            va: 100.0,
        }
    }
}

/// Wrapper around the simple `Bjt0Bundle`.
/// All methods delegate to the inner bundle, guaranteeing identical behaviour.
#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub struct Bjt1Bundle {
    inner: super::bjt0::Bjt0Bundle,
    // future fields can be added here
}

impl Bjt1Bundle {
    /// Create a new `Bjt1Bundle`. `value` may be `None` to use defaults.
    pub fn new(
        name: Arc<str>,
        base: Option<Variable>,
        collector: Option<Variable>,
        emitter: Option<Variable>,
        value: Option<Bjt1Options>,
    ) -> Self {
        // Convert Bjt1Options to Bjt0Options
        let opts0 = value.map(|v| super::bjt0::Bjt0Options {
            transistor_type: super::bjt0::TransistorType::default(),
            is: v.is,
            n: v.n,
            beta: v.beta,
            early_voltage: v.va,
            br: 1.0,
            nr: 1.0,
            var: 100.0,
            ikf: None,
            ikr: None,
            rb: None,
            re: None,
            rc: None,
            ise: None,
            isc: None,
            ne: 1.5,
            nc: 2.0,
            cje: None,
            cjc: None,
            vje: 0.75,
            vjc: 0.75,
            mje: 0.33,
            mjc: 0.33,
            tf: None,
            tr: None,
            // P2 defaults
            xti: 3.0,
            eg: 1.11,
            tnom: 300.15,
            xtf: None,
            vtf: None,
            itf: None,
            ptf: None,
            kf: None,
            af: None,
            cjs: None,
            mjs: 0.5,
            vjs: 0.75,
        });
        let inner = super::bjt0::Bjt0Bundle::new(name, base, collector, emitter, opts0, None);
        Self { inner }
    }

    // ---------------------------------------------------------------------
    // Simple forwarding API – matches the signature of `Bjt0Bundle`.
    // ---------------------------------------------------------------------
    pub fn name(&self) -> Arc<str> {
        self.inner.name()
    }
    pub fn b_idx(&self) -> Option<usize> {
        self.inner.b_idx()
    }
    pub fn c_idx(&self) -> Option<usize> {
        self.inner.c_idx()
    }
    pub fn e_idx(&self) -> Option<usize> {
        self.inner.e_idx()
    }
    pub fn triple_idx(&self) -> Option<TripleIdx<12>> {
        self.inner.triple_idx()
    }
    pub fn triples(&self, x_vec: &[Numeric]) -> Triples<Numeric, 16> {
        // Forward to inner implementation – still returns 16 entries as in Bjt0.
        self.inner.triples(x_vec)
    }
    pub fn pairs(&self, x_vec: &[Numeric]) -> Pairs<Numeric, 3> {
        self.inner.pairs(x_vec)
    }
    pub const fn inner(&self) -> &super::bjt0::Bjt0Bundle {
        &self.inner
    }
}

// Export the struct for the public module.
