// Controlled sources module
// This module implements the four types of controlled sources:
// - VCVS (Voltage-Controlled Voltage Source) - E source
// - VCCS (Voltage-Controlled Current Source) - G source
// - CCCS (Current-Controlled Current Source) - F source
// - CCVS (Current-Controlled Voltage Source) - H source

pub mod cccs;
pub mod ccvs;
pub mod help;
pub mod serde;
pub mod spice;
pub mod vccs;
pub mod vcvrs;

pub use cccs::{CCCSBundle, CCCSOptions};
pub use ccvs::{CCVSBundle, CCVSOptions};
pub use vccs::{VCCSBundle, VCCSOptions};
pub use vcvrs::{VCVSBundle, VCVSOptions};

#[cfg(test)]
mod tests;
