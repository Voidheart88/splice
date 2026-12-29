//! Constant MNA contributions of a sinusoidal current source.
//!
//! The DC pair and the AC excitation do not depend on the solution, the
//! frequency or the timestep; the time-dependent source value lives in
//! [`super::reactive`].

use super::ISourceSinBundle;
use crate::models::Pairs;
use crate::spot::{ComplexNumeric, Numeric};
use num::Complex;

/// The sinusoidal current source's AC excitation: the AC value if given,
/// otherwise the amplitude/phase phasor, injected at the source nodes.
pub fn isource_sin_ac_pairs(
    nodes: [Option<usize>; 2],
    ac_value: Option<Numeric>,
    amplitude: Numeric,
    phase: Numeric,
) -> Pairs<ComplexNumeric, 2> {
    let ac_current = ac_value.map_or_else(
        || {
            // Convert amplitude and phase to complex phasor
            let phase_rad = phase.to_radians();
            Complex::from_polar(amplitude, phase_rad)
        },
        |ac| Complex::new(ac, 0.0),
    );

    match nodes {
        [None, None] => Pairs::new(&[]),
        [Some(node0_idx), None] => Pairs::new(&[(node0_idx, -ac_current)]),
        [None, Some(node1_idx)] => Pairs::new(&[(node1_idx, ac_current)]),
        [Some(node0_idx), Some(node1_idx)] => {
            Pairs::new(&[(node0_idx, -ac_current), (node1_idx, ac_current)])
        }
    }
}

impl ISourceSinBundle {
    /// Returns the pairs representing the current source contributions to the vector b.
    /// For DC/OP analysis, uses the DC offset value.
    pub fn pairs(&self) -> Pairs<Numeric, 2> {
        match (&self.node0, &self.node1) {
            (None, None) => Pairs::new(&[]),
            (Some(node0), None) => Pairs::new(&[(node0.idx(), -self.dc_offset)]),
            (None, Some(node1)) => Pairs::new(&[(node1.idx(), self.dc_offset)]),
            (Some(node0), Some(node1)) => Pairs::new(&[
                (node0.idx(), -self.dc_offset),
                (node1.idx(), self.dc_offset),
            ]),
        }
    }

    /// Returns the AC pairs for AC analysis.
    /// Uses the AC value if provided, otherwise uses amplitude with phase.
    pub fn ac_pairs(&self) -> Pairs<ComplexNumeric, 2> {
        isource_sin_ac_pairs(
            [
                self.node0.as_ref().map(|v| v.idx()),
                self.node1.as_ref().map(|v| v.idx()),
            ],
            self.ac_value,
            self.amplitude,
            self.phase,
        )
    }
}
