mod bjt0;
mod bjt1;
pub(crate) mod serde;
pub(crate) mod spice;

pub use bjt0::{BJTACParams, Bjt0Bundle, Bjt0Options, TransistorType};
pub use bjt1::Bjt1Bundle;
pub use serde::{Bjt0OptionsSerde, Bjt1OptionsSerde, SerdeBjt0, SerdeBjt1};

#[cfg(test)]
mod tests;
