use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoreError(pub String);

impl CoreError {
    pub fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

impl fmt::Display for CoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for CoreError {}

impl From<String> for CoreError {
    fn from(value: String) -> Self {
        Self(value)
    }
}

impl From<&str> for CoreError {
    fn from(value: &str) -> Self {
        Self(value.to_string())
    }
}

impl From<std::io::Error> for CoreError {
    fn from(value: std::io::Error) -> Self {
        Self(format!("I/O error: {value}"))
    }
}

impl From<serde_json::Error> for CoreError {
    fn from(value: serde_json::Error) -> Self {
        Self(format!("JSON error: {value}"))
    }
}

impl From<png::DecodingError> for CoreError {
    fn from(value: png::DecodingError) -> Self {
        Self(format!("PNG decode error: {value}"))
    }
}

pub type Result<T> = std::result::Result<T, CoreError>;
