//! Reactive MNA contributions of a pulse current source.
//!
//! The source value follows the pulse waveform during a transient analysis.
//!
//! The value is data-taking: the free functions below work on the packed
//! waveform parameters `[initial, pulsed, delay, rise, fall, width, period]`,
//! the device store calls them per source; the [`ISourcePulseBundle`]
//! methods delegate to them.

use super::ISourcePulseBundle;
use crate::models::Pairs;
use crate::models::terminal_utils::isource_pairs;
use crate::spot::Numeric;
use num::Zero;

/// The pulse waveform current at one time.
///
/// The pulse waveform:
/// - t < `delay`: `initial`
/// - `delay` <= t < `delay` + `rise`: linear rise to `pulsed`
/// - `delay` + `rise` <= t < `delay` + `rise` + `width`: `pulsed`
/// - `delay` + `rise` + `width` <= t < `delay` + `rise` + `width` + `fall`:
///   linear fall to `initial`
/// - after: `initial` (or repeats if `period` > 0)
fn pulse_current_at(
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
        // Rising edge - linear interpolation
        if rise_time > Numeric::zero() {
            let slope = effective_time / rise_time;
            (pulsed_value - initial_value).mul_add(slope, initial_value)
        } else {
            pulsed_value
        }
    } else if effective_time < pulse_end {
        // At pulsed value
        pulsed_value
    } else if effective_time < fall_end {
        // Falling edge - linear interpolation
        if fall_time > Numeric::zero() {
            let fall_progress = (effective_time - pulse_end) / fall_time;
            (pulsed_value - initial_value).mul_add(-fall_progress, pulsed_value)
        } else {
            initial_value
        }
    } else {
        // After pulse - back to initial value
        initial_value
    }
}

/// The pulse source value at `time`: the initial value without a time.
pub fn pulse_current_value(params: [Numeric; 7], time: Option<&Numeric>) -> Numeric {
    time.map_or(params[0], |t| pulse_current_at(params, *t))
}

impl ISourcePulseBundle {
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

    /// Returns the pairs representing the current source contributions to the vector b.
    /// For transient analysis, uses the current value at the given time.
    pub fn pairs_at_time(&self, time: Option<&Numeric>) -> Pairs<Numeric, 2> {
        let value = pulse_current_value(self.pulse_params(), time);
        isource_pairs([self.node0_idx(), self.node1_idx()], value)
    }

    /// Returns the current value at a given time for transient analysis
    /// (see the free function).
    pub fn current_at_time(&self, time: Numeric) -> Numeric {
        pulse_current_at(self.pulse_params(), time)
    }
}
