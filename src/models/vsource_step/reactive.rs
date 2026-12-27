//! Reactive MNA contributions of a step voltage source.
//!
//! The source value switches at `step_time` during a transient analysis;
//! without a time it is the initial value.
//!
//! The value is data-taking: the free function below works on the packed
//! waveform parameters, the device store calls it per source; the
//! [`VSourceStepBundle`] method delegates to it.

use super::VSourceStepBundle;
use crate::models::Pairs;
use crate::spot::Numeric;

/// The step source value at `time`: the initial value without a time,
/// `final_value` from `step_time` on, `initial_value` before.
pub fn step_value(
    initial_value: Numeric,
    final_value: Numeric,
    step_time: Numeric,
    time: Option<&Numeric>,
) -> Numeric {
    time.map_or(initial_value, |t| {
        // For transient analysis: step function
        if *t >= step_time {
            final_value
        } else {
            initial_value
        }
    })
}

impl VSourceStepBundle {
    /// Returns the pairs representing vector b.
    pub fn pairs(&self, time: Option<&Numeric>) -> Pairs<Numeric, 2> {
        Pairs::new(&[(
            self.branch_idx(),
            step_value(self.initial_value, self.final_value, self.step_time, time),
        )])
    }
}
