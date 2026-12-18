//! Reactive MNA contributions of a step voltage source.
//!
//! The source value switches at `step_time` during a transient analysis;
//! without a time it is the initial value.

use super::VSourceStepBundle;
use crate::models::Pairs;
use crate::spot::Numeric;

impl VSourceStepBundle {
    /// Returns the pairs representing vector b.
    pub fn pairs(&self, time: Option<&Numeric>) -> Pairs<Numeric, 2> {
        let value = time.map_or(self.initial_value, |t| {
            // For transient analysis: step function
            if *t >= self.step_time {
                self.final_value
            } else {
                self.initial_value
            }
        });
        Pairs::new(&[(self.branch_idx(), value)])
    }
}
