//! Constant MNA contributions of a pulse voltage source.
//!
//! The MNA structure and the AC excitation do not depend on the solution,
//! the frequency or the timestep; the time-dependent source value lives in
//! [`super::reactive`].

use super::VSourcePulseBundle;
use crate::models::*;
use crate::spot::*;
use num::Zero;

impl VSourcePulseBundle {
    /// Returns the AC pairs.
    pub fn ac_pairs(&self) -> Pairs<ComplexNumeric, 2> {
        let Some(ac_val) = self.ac_value else {
            return Pairs::new(&[]);
        };
        Pairs::new(&[(
            self.branch.idx(),
            ComplexNumeric {
                re: ac_val,
                im: Numeric::zero(),
            },
        )])
    }
}
