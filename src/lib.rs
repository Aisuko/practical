//! Prompt-based research methods. Each paper is a feature and a module.

pub mod core;

#[cfg(feature = "acps")]
pub mod acps;
#[cfg(feature = "ca2kg")]
pub mod ca2kg;
#[cfg(feature = "fairtot")]
pub mod fairtot;
