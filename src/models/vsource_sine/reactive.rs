//! Reactive MNA contributions of a sinusoidal voltage source.
//!
//! The source value is a function of time during a transient analysis;
//! without a time it is the DC offset.
//!
//! The value is data-taking: the free function below works on the packed
//! waveform parameters and the device store calls it per source.

use crate::spot::{NUMERIC_PI, Numeric};

/// The sinusoidal source value at `time`: the DC offset without a time,
/// `dc_offset + amplitude·sin(2π·frequency·t + phase)` with one (the phase
/// is in radians).
pub fn sine_value(
    dc_offset: Numeric,
    amplitude: Numeric,
    frequency: Numeric,
    phase: Numeric,
    time: Option<&Numeric>,
) -> Numeric {
    time.map_or(dc_offset, |t| {
        // For transient analysis: DC offset plus the sinusoidal part
        let angular_freq = Numeric::from(2.0) * NUMERIC_PI * frequency;
        let phase_angle = angular_freq.mul_add(*t, phase);
        amplitude.mul_add(phase_angle.sin(), dc_offset)
    })
}
