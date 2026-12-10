/// The MOSFET Module. Encapsulates MOSFET models and parsing.
mod mos0;
pub(crate) mod serde;
pub(crate) mod spice;

#[cfg(test)]
mod tests;

pub use mos0::{ChannelType, MOSFETACParams, Mos0Bundle, Mos0Options};
