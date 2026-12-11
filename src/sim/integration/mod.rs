//! Integration method support for transient simulation.
//!
//! Integration is orthogonal to the circuit elements: the companion-model
//! coefficients are computed once per timestep by [`CompanionCoeffs`] and
//! shared by every reactive element, so no element needs to know which
//! integration method is active and no dynamic dispatch happens in the hot
//! loop.

mod companion;

pub use companion::{COMPANION_MAX_ORDER, CompanionCoeffs};
