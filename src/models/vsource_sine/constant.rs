//! Constant MNA contributions of a sinusoidal voltage source.
//!
//! The MNA structure and the AC excitation do not depend on the solution,
//! the frequency or the timestep; the time-dependent source value lives in
//! [`super::reactive`].

use super::VSourceSinBundle;
use crate::models::*;
use crate::spot::*;
use num::{Complex, Zero};

impl VSourceSinBundle {
    /// Returns the AC pairs representing vector b.
    pub fn ac_pairs(&self) -> Pairs<ComplexNumeric, 2> {
        let Some(ac_val) = self.ac_value else {
            return Pairs::new(&[]);
        };
        Pairs::new(&[(
            self.branch_idx(),
            Complex {
                re: ac_val,
                im: Numeric::zero(),
            },
        )])
    }
}
