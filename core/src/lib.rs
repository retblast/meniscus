//! Shared design values and preference policy for R-suite applications.
mod error;
pub mod policy;
pub mod theme;
pub use error::Error;
pub type Result<T> = std::result::Result<T, Error>;
