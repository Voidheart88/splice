//! Capability kind of a resolved model.
//!
//! Every element declares what its model is capable of contributing to an
//! analysis - constant stamps only, frequency/time-dependent stamps,
//! solution-dependent stamps, or both. The kind is a property of the model
//! data (inline parameters or model card), not of the analysis: an OP simply
//! never asks for a reactive stamp, an AC sweep never asks for a Newton delta
//! of a linear element.
//!
//! [`ModelKind`] is a per-family classification: [`Element::model_kind`]
//! exposes it on the read-only view and the device store carries a
//! `MODEL_KINDS` table so it survives the element-vector deletion. The
//! companion/reactive coherence rule is verified by a test - slice 3b-ii moved
//! it out of the assembly path, which now stamps every family from the store
//! unconditionally, so there is no per-element dispatch left to validate.

/// What an element's stamps can depend on.
///
/// The variants are ordered from the least to the most capable, so
/// `kind >= ModelKind::Nonlinear` is a valid capability test.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ModelKind {
    /// Constant stamps only: assemble once.
    Linear,
    /// Constant stamps plus stamps that change with frequency or time step.
    LinearReactive,
    /// Constant stamps plus stamps that depend on the solution.
    Nonlinear,
    /// All three: solution- and frequency/time-dependent stamps.
    NonlinearReactive,
}

impl ModelKind {
    /// Whether the kind has solution-dependent (per Newton) stamps.
    #[must_use]
    pub const fn is_nonlinear(self) -> bool {
        matches!(self, Self::Nonlinear | Self::NonlinearReactive)
    }

    /// Whether the kind has frequency/time-dependent stamps.
    #[must_use]
    pub const fn is_reactive(self) -> bool {
        matches!(self, Self::LinearReactive | Self::NonlinearReactive)
    }

    /// The kind with the reactive capability added.
    #[must_use]
    pub const fn with_reactive(self) -> Self {
        match self {
            Self::Linear | Self::LinearReactive => Self::LinearReactive,
            Self::Nonlinear | Self::NonlinearReactive => Self::NonlinearReactive,
        }
    }

    /// The kind with the nonlinear capability added.
    #[must_use]
    pub const fn with_nonlinear(self) -> Self {
        match self {
            Self::Linear | Self::Nonlinear => Self::Nonlinear,
            Self::LinearReactive | Self::NonlinearReactive => Self::NonlinearReactive,
        }
    }
}
