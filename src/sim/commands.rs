//! Analysis commands of a simulation.
//!
//! [`SimulationCommand`] is one analysis directive (`.op`, `.dc`, `.ac`,
//! `.tran`) as emitted by the frontends; [`ACMode`] is the AC sweep spacing.

use std::sync::Arc;

use crate::{frontends::FrontendError, spot::*};

/// Represents different simulation commands in a circuit simulator.
#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub enum SimulationCommand {
    /// Represents an operating point analysis command.
    Op,
    /// Represents a transient analysis command.
    Tran(Numeric, Numeric), //Transient (Timestep, Stop Time)
    /// Represents an AC analysis command.
    Ac(AcSweep),
    /// Represents a DC analysis command.
    Dc(
        Arc<str>,                                      // DC Source Name
        Numeric,                                       // Start Value
        Numeric,                                       // Stop Value
        Numeric,                                       // Step Value
        Option<(Arc<str>, Numeric, Numeric, Numeric)>, // Optional second Source
    ),
}

/// Represents the ac simulation options
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum ACMode {
    #[default]
    Lin,
    Dec,
    Oct,
}

impl TryFrom<&str> for ACMode {
    type Error = FrontendError;

    fn try_from(value: &str) -> Result<Self, FrontendError> {
        match value.to_lowercase().as_str() {
            "dec" => Ok(Self::Dec),
            "lin" => Ok(Self::Lin),
            "oct" => Ok(Self::Oct),
            _ => Err(FrontendError::ParseError(value.into())),
        }
    }
}

/// One AC sweep: start/stop frequency, point count and spacing.
#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub struct AcSweep {
    /// Start frequency (Hz).
    pub fstart: Numeric,
    /// Stop frequency (Hz).
    pub fend: Numeric,
    /// Point count (interpretation depends on `mode`).
    pub steps: usize,
    /// Sweep spacing.
    pub mode: ACMode,
}

impl AcSweep {
    /// Creates a sweep from its parts.
    pub const fn new(fstart: Numeric, fend: Numeric, steps: usize, mode: ACMode) -> Self {
        Self {
            fstart,
            fend,
            steps,
            mode,
        }
    }
}

/// What a `.step` command sweeps.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd)]
pub enum StepTarget {
    /// Step an independent source DC value (V/I name).
    Source(Arc<str>),
    /// Step simulation temperature (degrees C).
    Temp,
}

/// One `.step` sweep specification.
#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub struct StepSpec {
    /// Target being stepped.
    pub target: StepTarget,
    /// Values to apply, in order.
    pub values: Vec<Numeric>,
}

impl StepSpec {
    /// Create a new step spec.
    pub const fn new(target: StepTarget, values: Vec<Numeric>) -> Self {
        Self { target, values }
    }
}
