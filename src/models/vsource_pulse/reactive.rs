//! Reactive MNA contributions of a pulse voltage source.
//!
//! The source value follows the pulse waveform during a transient analysis;
//! without a time it is the initial value.
//!
//! The value is data-taking: the free functions below work on the packed
//! waveform parameters `[initial, pulsed, delay, rise, fall, width, period]`,
//! the device store calls them per source; the [`VSourcePulseBundle`]
//! methods delegate to them.

use super::VSourcePulseBundle;
use crate::models::Pairs;
use crate::spot::Numeric;
use num::Zero;

/// The pulse waveform voltage at one time.
///
/// The pulse waveform:
/// - t < `delay`: `initial`
/// - `delay` <= t < `delay` + `rise`: linear rise to `pulsed`
/// - `delay` + `rise` <= t < `delay` + `rise` + `width`: `pulsed`
/// - `delay` + `rise` + `width` <= t < `delay` + `rise` + `width` + `fall`:
///   linear fall to `initial`
/// - after: `initial` (or repeats if `period` > 0)
fn pulse_at(
    [
        initial_value,
        pulsed_value,
        delay_time,
        rise_time,
        fall_time,
        pulse_width,
        period,
    ]: [Numeric; 7],
    time: Numeric,
) -> Numeric {
    // Handle periodic pulses
    let effective_time = if period > Numeric::zero() {
        // For periodic pulses, find the time within the current period
        let time_since_delay = time - delay_time;
        if time_since_delay < Numeric::zero() {
            return initial_value;
        }
        time_since_delay % period
    } else {
        // Single pulse - use absolute time
        if time < delay_time {
            return initial_value;
        }
        time - delay_time
    };

    let rise_end = rise_time;
    let pulse_end = rise_end + pulse_width;
    let fall_end = pulse_end + fall_time;

    if effective_time < rise_end {
        // effective_time is non-negative, so rise_time > 0 here.
        let slope = effective_time / rise_time;
        (pulsed_value - initial_value).mul_add(slope, initial_value)
    } else if effective_time < pulse_end {
        // At pulsed value
        pulsed_value
    } else if effective_time < fall_end {
        // Falling edge - linear interpolation
        // effective_time >= pulse_end, so fall_time > 0 here.
        let fall_progress = (effective_time - pulse_end) / fall_time;
        (pulsed_value - initial_value).mul_add(-fall_progress, pulsed_value)
    } else {
        // After pulse - back to initial value
        initial_value
    }
}

/// The pulse source value at `time`: the initial value without a time.
pub fn pulse_value(params: [Numeric; 7], time: Option<&Numeric>) -> Numeric {
    time.map_or(params[0], |t| pulse_at(params, *t))
}

impl VSourcePulseBundle {
    /// The packed waveform parameters
    /// `[initial, pulsed, delay, rise, fall, width, period]`.
    const fn pulse_params(&self) -> [Numeric; 7] {
        [
            self.initial_value,
            self.pulsed_value,
            self.delay_time,
            self.rise_time,
            self.fall_time,
            self.pulse_width,
            self.period,
        ]
    }

    /// Voltage of the pulse waveform at `time` (see the free function).
    pub fn voltage_at_time(&self, time: Numeric) -> Numeric {
        pulse_at(self.pulse_params(), time)
    }

    /// Returns the pairs representing vector b.
    pub fn pairs(&self, time: Option<&Numeric>) -> Pairs<Numeric, 2> {
        Pairs::new(&[(self.branch.idx(), pulse_value(self.pulse_params(), time))])
    }
}
