//! Reactive MNA contributions of a sinusoidal current source.
//!
//! The source value is a function of time during a transient analysis.

use super::ISourceSinBundle;
use crate::models::Pairs;
use crate::spot::{NUMERIC_PI, Numeric};

impl ISourceSinBundle {
    /// Returns the pairs representing the current source contributions to the vector b.
    /// For transient analysis, uses the sinusoidal current at the given time.
    pub fn pairs_at_time(&self, time: Option<&Numeric>) -> Pairs<Numeric, 2> {
        let value = time.map_or(self.dc_offset, |t| {
            // Calculate sinusoidal current: dc_offset + amplitude * sin(2*pi*frequency*t + phase)
            let angular_freq = Numeric::from(2.0) * NUMERIC_PI * self.frequency;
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
