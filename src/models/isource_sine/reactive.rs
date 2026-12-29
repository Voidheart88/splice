//! Reactive MNA contributions of a sinusoidal current source.
//!
//! The source value is a function of time during a transient analysis;
//! without a time it is the DC offset.
//!
//! The value is data-taking: the free function below works on the packed
//! waveform parameters, the device store calls it per source; the
//! [`ISourceSinBundle`] method delegates to it.

use super::ISourceSinBundle;
use crate::models::Pairs;
use crate::models::terminal_utils::isource_pairs;
use crate::spot::{NUMERIC_PI, Numeric};

/// The sinusoidal source value at `time`: the DC offset without a time,
/// `dc_offset + amplitude·sin(2π·frequency·t + phase)` with one (the phase
/// is in degrees).
pub fn sine_current_value(
    dc_offset: Numeric,
    amplitude: Numeric,
    frequency: Numeric,
    phase: Numeric,
    time: Option<&Numeric>,
) -> Numeric {
    time.map_or(dc_offset, |t| {
        // Calculate sinusoidal current: dc_offset + amplitude * sin(2*pi*frequency*t + phase)
        let angular_freq = Numeric::from(2.0) * NUMERIC_PI * frequency;
        let phase_rad = phase.to_radians();
        amplitude.mul_add(angular_freq.mul_add(*t, phase_rad).sin(), dc_offset)
    })
}

impl ISourceSinBundle {
    /// Returns the pairs representing the current source contributions to the vector b.
    pub fn pairs_at_time(&self, time: Option<&Numeric>) -> Pairs<Numeric, 2> {
        let value = sine_current_value(
            self.dc_offset,
            self.amplitude,
            self.frequency,
            self.phase,
            time,
        );
        isource_pairs([self.node0_idx(), self.node1_idx()], value)
    }
}
