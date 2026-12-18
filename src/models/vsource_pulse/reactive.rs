//! Reactive MNA contributions of a pulse voltage source.
//!
//! The source value follows the pulse waveform during a transient analysis;
//! without a time it is the initial value.

use super::VSourcePulseBundle;
use crate::models::Pairs;
use crate::spot::Numeric;
use num::Zero;

impl VSourcePulseBundle {
    /// Voltage of the pulse waveform at `time`.
    ///
    /// The pulse waveform:
    /// - t < `delay_time`: `initial_value`
    /// - `delay_time` <= t < `delay_time` + `rise_time`: linear rise to `pulsed_value`
    /// - `delay_time` + `rise_time` <= t < `delay_time` + `rise_time` + `pulse_width`: `pulsed_value`
    /// - `delay_time` + `rise_time` + `pulse_width` <= t < `delay_time` + `rise_time` + `pulse_width` + `fall_time`: linear fall to `initial_value`
    /// - t >= `delay_time` + `rise_time` + `pulse_width` + `fall_time`: `initial_value` (or repeats if period > 0)
    pub fn voltage_at_time(&self, time: Numeric) -> Numeric {
        // Handle periodic pulses
        let effective_time = if self.period > Numeric::zero() {
            // For periodic pulses, find the time within the current period
            let time_since_delay = time - self.delay_time;
            if time_since_delay < Numeric::zero() {
                return self.initial_value;
            }
            time_since_delay % self.period
        } else {
            // Single pulse - use absolute time
            if time < self.delay_time {
                return self.initial_value;
            }
            time - self.delay_time
        };

        let rise_end = self.rise_time;
        let pulse_end = rise_end + self.pulse_width;
        let fall_end = pulse_end + self.fall_time;

        if effective_time < rise_end {
            // effective_time is non-negative, so rise_time > 0 here.
            let slope = effective_time / self.rise_time;
            (self.pulsed_value - self.initial_value).mul_add(slope, self.initial_value)
        } else if effective_time < pulse_end {
            // At pulsed value
            self.pulsed_value
        } else if effective_time < fall_end {
            // Falling edge - linear interpolation
            // effective_time >= pulse_end, so fall_time > 0 here.
            let fall_progress = (effective_time - pulse_end) / self.fall_time;
            (self.pulsed_value - self.initial_value).mul_add(-fall_progress, self.pulsed_value)
        } else {
            // After pulse - back to initial value
            self.initial_value
        }
    }

    /// Returns the pairs representing vector b.
    pub fn pairs(&self, time: Option<&Numeric>) -> Pairs<Numeric, 2> {
        let value = time.map_or(self.initial_value, |t| self.voltage_at_time(*t));
        Pairs::new(&[(self.branch.idx(), value)])
    }
}
