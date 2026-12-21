//! Shared design values and preference policy for R-suite applications.
pub mod appearance;
mod error;
pub mod patterns;
pub mod policy;
pub mod theme;
pub use error::Error;
pub type Result<T> = std::result::Result<T, Error>;
