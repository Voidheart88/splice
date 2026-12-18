//! Reactive MNA contributions of a pulse current source.
//!
//! The source value follows the pulse waveform during a transient analysis.

use super::ISourcePulseBundle;
use crate::models::Pairs;
use crate::spot::Numeric;
use num::Zero;

impl ISourcePulseBundle {
    /// Returns the pairs representing the current source contributions to the vector b.
    /// For transient analysis, uses the current value at the given time.
    pub fn pairs_at_time(&self, time: Option<&Numeric>) -> Pairs<Numeric, 2> {
        let value = time.map_or(self.initial_value, |t| self.current_at_time(*t));
        match (&self.node0, &self.node1) {
            (None, None) => Pairs::new(&[]),
            (Some(node0), None) => Pairs::new(&[(node0.idx(), -value)]),
            (None, Some(node1)) => Pairs::new(&[(node1.idx(), value)]),
            (Some(node0), Some(node1)) => {
                Pairs::new(&[(node0.idx(), -value), (node1.idx(), value)])
            }
        }
    }

    /// Returns the current value at a given time for transient analysis.
    ///
    /// The pulse waveform:
    /// - t < `delay_time`: `initial_value`
    /// - `delay_time` <= t < `delay_time` + `rise_time`: linear rise to `pulsed_value`
    /// - `delay_time` + `rise_time` <= t < `delay_time` + `rise_time` + `pulse_width`: `pulsed_value`
    /// - `delay_time` + `rise_time` + `pulse_width` <= t < `delay_time` + `rise_time` + `pulse_width` + `fall_time`: linear fall to `initial_value`
    /// - t >= `delay_time` + `rise_time` + `pulse_width` + `fall_time`: `initial_value` (or repeats if period > 0)
    pub fn current_at_time(&self, time: Numeric) -> Numeric {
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
            // Rising edge - linear interpolation
            if self.rise_time > Numeric::zero() {
                let slope = effective_time / self.rise_time;
                (self.pulsed_value - self.initial_value).mul_add(slope, self.initial_value)
            } else {
                self.pulsed_value
            }
        } else if effective_time < pulse_end {
            // At pulsed value
            self.pulsed_value
        } else if effective_time < fall_end {
            // Falling edge - linear interpolation
            if self.fall_time > Numeric::zero() {
                let fall_progress = (effective_time - pulse_end) / self.fall_time;
                (self.pulsed_value - self.initial_value).mul_add(-fall_progress, self.pulsed_value)
            } else {
                self.initial_value
            }
        } else {
            // After pulse - back to initial value
            self.initial_value
        }
    }
}
