/// The `ISourceSin` Module. This module encapsulates everything regarding a sinusoidal current source bundle.
pub(crate) mod serde;
pub(crate) mod spice;

use super::*;
use num::Complex;
use std::sync::Arc;

/// A structure representing a sinusoidal current source.
#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub struct ISourceSinBundle {
    name: Arc<str>,
    node0: Option<Variable>,
    node1: Option<Variable>,
    dc_offset: Numeric,
    amplitude: Numeric,
    frequency: Numeric,
    phase: Numeric,
    ac_value: Option<Numeric>,
}

/// Builder for ISourceSinBundle
pub struct ISourceSinBuilder {
    name: Arc<str>,
    node0: Option<Variable>,
    node1: Option<Variable>,
    dc_offset: Numeric,
    amplitude: Numeric,
    frequency: Numeric,
    phase: Numeric,
    ac_value: Option<Numeric>,
}

impl ISourceSinBundle {
    /// Creates a new ISourceSinBuilder with required parameters
    pub fn builder(name: Arc<str>) -> ISourceSinBuilder {
        ISourceSinBuilder {
            name,
            node0: None,
            node1: None,
            dc_offset: 0.0,
            amplitude: 0.0,
            frequency: 0.0,
            phase: 0.0,
            ac_value: None,
        }
    }

    /// Creates a new `ISourceSinBundle` object with all parameters
    #[deprecated(since = "0.5.2", note = "Use the builder pattern instead")]
    #[allow(clippy::too_many_arguments)]
    pub const fn new(
        name: Arc<str>,
        node0: Option<Variable>,
        node1: Option<Variable>,
        dc_offset: Numeric,
        amplitude: Numeric,
        frequency: Numeric,
        phase: Numeric,
        ac_value: Option<Numeric>,
    ) -> Self {
        Self {
            name,
            node0,
            node1,
            dc_offset,
            amplitude,
            frequency,
            phase,
            ac_value,
        }
    }

    /// Returns the name of the sinusoidal current source.
    pub fn name(&self) -> Arc<str> {
        self.name.clone()
    }

    /// Returns the pairs representing the current source contributions to the vector b.
    /// For DC/OP analysis, uses the DC offset value.
    pub fn pairs(&self) -> Pairs<Numeric, 2> {
        match (&self.node0, &self.node1) {
            (None, None) => Pairs::new(&[]),
            (Some(node0), None) => Pairs::new(&[(node0.idx(), -self.dc_offset)]),
            (None, Some(node1)) => Pairs::new(&[(node1.idx(), self.dc_offset)]),
            (Some(node0), Some(node1)) => Pairs::new(&[
                (node0.idx(), -self.dc_offset),
                (node1.idx(), self.dc_offset),
            ]),
        }
    }

    /// Returns the AC pairs for AC analysis.
    /// Uses the AC value if provided, otherwise uses amplitude with phase.
    pub fn ac_pairs(&self) -> Pairs<ComplexNumeric, 2> {
        let ac_current = self.ac_value.map_or_else(
            || {
                // Convert amplitude and phase to complex phasor
                let phase_rad = self.phase.to_radians();
                Complex::from_polar(self.amplitude, phase_rad)
            },
            |ac| Complex::new(ac, 0.0),
        );

        match (&self.node0, &self.node1) {
            (None, None) => Pairs::new(&[]),
            (Some(node0), None) => Pairs::new(&[(node0.idx(), -ac_current)]),
            (None, Some(node1)) => Pairs::new(&[(node1.idx(), ac_current)]),
            (Some(node0), Some(node1)) => {
                Pairs::new(&[(node0.idx(), -ac_current), (node1.idx(), ac_current)])
            }
        }
    }

    /// Returns the pairs representing the current source contributions to the vector b.
    /// For transient analysis, uses the sinusoidal current at the given time.
    pub fn pairs_at_time(&self, time: Option<&Numeric>) -> Pairs<Numeric, 2> {
        let value = time.map_or(self.dc_offset, |t| {
            // Calculate sinusoidal current: dc_offset + amplitude * sin(2*pi*frequency*t + phase)
            let angular_freq = 2.0 * std::f64::consts::PI * self.frequency;
            let phase_rad = self.phase.to_radians();
            self.amplitude
                .mul_add(angular_freq.mul_add(*t, phase_rad).sin(), self.dc_offset)
        });
        match (&self.node0, &self.node1) {
            (None, None) => Pairs::new(&[]),
            (Some(node0), None) => Pairs::new(&[(node0.idx(), -value)]),
            (None, Some(node1)) => Pairs::new(&[(node1.idx(), value)]),
            (Some(node0), Some(node1)) => {
                Pairs::new(&[(node0.idx(), -value), (node1.idx(), value)])
            }
        }
    }
}

impl ISourceSinBuilder {
    pub fn nodes(mut self, node0: Option<Variable>, node1: Option<Variable>) -> Self {
        self.node0 = node0;
        self.node1 = node1;
        self
    }

    pub fn dc_offset(mut self, val: Numeric) -> Self {
        self.dc_offset = val;
        self
    }

    pub fn amplitude(mut self, val: Numeric) -> Self {
        self.amplitude = val;
        self
    }

    pub fn frequency(mut self, val: Numeric) -> Self {
        self.frequency = val;
        self
    }

    pub fn phase(mut self, val: Numeric) -> Self {
        self.phase = val;
        self
    }

    pub fn ac_value(mut self, val: Option<Numeric>) -> Self {
        self.ac_value = val;
        self
    }

    pub fn build(self) -> ISourceSinBundle {
        ISourceSinBundle {
            name: self.name,
            node0: self.node0,
            node1: self.node1,
            dc_offset: self.dc_offset,
            amplitude: self.amplitude,
            frequency: self.frequency,
            phase: self.phase,
            ac_value: self.ac_value,
        }
    }
}

#[cfg(test)]
mod tests;
