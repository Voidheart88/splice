//! Reactive MNA contributions of a sinusoidal voltage source.
//!
//! The source value is a function of time during a transient analysis;
//! without a time it is the DC offset.

use super::VSourceSinBundle;
use crate::models::Pairs;
use crate::spot::{NUMERIC_PI, Numeric};

impl VSourceSinBundle {
    /// Returns the pairs representing vector b.
    pub fn pairs(&self, time: Option<&Numeric>) -> Pairs<Numeric, 2> {
        let value = time.map_or(self.dc_offset, |t| {
            // For transient analysis: AC component only (sinusoidal part)
            let angular_freq = Numeric::from(2.0) * NUMERIC_PI * self.frequency;
            let phase_angle = angular_freq.mul_add(*t, self.phase);
            self.amplitude * phase_angle.sin()
        });
        Pairs::new(&[(self.branch_idx(), value)])
    }
}
