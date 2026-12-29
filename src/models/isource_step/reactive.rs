//! Reactive MNA contributions of a step current source.
//!
//! The source value switches at `delay_time` during a transient analysis.
//!
//! The value is data-taking: the free function below works on the packed
//! waveform parameters, the device store calls it per source; the
//! [`ISourceStepBundle`] methods delegate to it.

use super::ISourceStepBundle;
use crate::spot::Numeric;

/// The step source value at `time`: the initial value before `delay_time`,
/// `final_value` from `delay_time` on.
pub fn step_current_value(
    initial_value: Numeric,
    final_value: Numeric,
    delay_time: Numeric,
    time: Option<&Numeric>,
) -> Numeric {
    time.map_or(initial_value, |t| {
        // For transient analysis: step function
        if *t < delay_time {
            initial_value
        } else {
            final_value
        }
    })
}

impl ISourceStepBundle {
    /// Returns the current value at a given time.
    /// For transient analysis, returns `initial_value` before `delay_time`, `final_value` after.
    pub fn current_at_time(&self, time: Numeric) -> Numeric {
        step_current_value(
            self.initial_value,
            self.final_value,
            self.delay_time,
            Some(&time),
        )
    }
}
