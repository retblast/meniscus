#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    Io(String),
    InvalidColor(String),
    Custom(String),
}

impl Error {
    /// Build an error with a human-readable message.
    pub fn custom(message: impl Into<String>) -> Self {
        Self::Custom(message.into())
    }
}
impl From<String> for Error {
    fn from(message: String) -> Self {
        Self::Custom(message)
    }
}
impl From<&str> for Error {
    fn from(message: &str) -> Self {
        Self::Custom(message.into())
    }
}
impl From<std::io::Error> for Error {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error.to_string())
    }
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(message) | Self::InvalidColor(message) | Self::Custom(message) => {
                f.write_str(message)
            }
        }
    }
}
impl std::error::Error for Error {}

#[cfg(test)]
mod tests {
    use super::Error;

    #[test]
    fn test_core_error_display_variants() {
        assert_eq!(Error::Io("disk full".into()).to_string(), "disk full");
        assert_eq!(Error::InvalidColor("bad hex".into()).to_string(), "bad hex");
        assert_eq!(Error::custom("oops").to_string(), "oops");
    }
}
