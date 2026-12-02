// Guesser module - internal implementation for initial guess generation.
// Not part of the public API, used internally by sim module.

pub mod default;
pub mod traits;

pub use default::StandardGuesser;
pub use traits::{GuesserOptions, new_guesser};
// Note: Guesser trait is used indirectly through new_guesser() return type
