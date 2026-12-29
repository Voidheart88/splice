//! JFET model implementation.
//!
//! Implements the Shichman-Hodges model with:
//! - Triode and saturation regions
//! - Channel-length modulation
//! - Gate junction diode currents
//! - Junction capacitances
//!
//! The stamps are grouped by contribution: [`nonlinear`] holds the channel
//! and gate junction terms evaluated per Newton iteration, [`reactive`] the
//! small-signal AC model.

pub mod nonlinear;
pub mod reactive;

pub use reactive::JFETACParams;
