//! Shared pieces of the `practical` crates: an OpenAI-compatible client,
//! `\boxed{}` parsing and calibration metrics.

mod client;
pub mod metrics;
mod parse;

pub use client::{Client, Message};
pub use parse::boxed;

/// Errors returned by every `practical` crate.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The request could not be sent or the response could not be read.
    #[error("request failed: {0}")]
    Http(#[from] reqwest::Error),
    /// The server answered with a non-success status.
    #[error("API returned {status}: {body}")]
    Api { status: u16, body: String },
    /// The model or server replied with something that cannot be used.
    #[error("unexpected response: {0}")]
    Response(String),
    /// The caller passed invalid arguments.
    #[error("invalid input: {0}")]
    Input(String),
}

pub type Result<T> = std::result::Result<T, Error>;
