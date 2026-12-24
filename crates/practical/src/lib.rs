//! Prompt-based research methods. Each paper is a feature and a module.

pub use practical_core as core;

#[cfg(feature = "acps")]
pub use practical_acps as acps;
#[cfg(feature = "ca2kg")]
pub use practical_ca2kg as ca2kg;
#[cfg(feature = "fairtot")]
pub use practical_fairtot as fairtot;
