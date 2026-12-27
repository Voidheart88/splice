/// The MOSFET Module. Encapsulates MOSFET models and parsing.
pub mod mos0;
pub mod serde;
pub mod spice;

#[cfg(test)]
mod tests;

pub use mos0::{ChannelType, MOSFETACParams, Mos0Bundle, Mos0Options};
