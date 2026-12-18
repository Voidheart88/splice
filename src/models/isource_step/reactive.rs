//! Reactive MNA contributions of a step current source.
//!
//! The source value switches at `step_time` during a transient analysis.

use super::ISourceStepBundle;
use crate::models::Pairs;
use crate::spot::Numeric;

impl ISourceStepBundle {
    /// Returns the current value at a given time.
    /// For transient analysis, returns `initial_value` before `delay_time`, `final_value` after.
    pub fn current_at_time(&self, time: Numeric) -> Numeric {
        if time < self.delay_time {
            self.initial_value
        } else {
            self.final_value
        }
    }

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
}
