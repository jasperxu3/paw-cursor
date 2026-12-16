use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoreError {
    message: String,
    code: Option<u32>,
}

impl CoreError {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            code: None,
        }
    }

    /// Attach the underlying Win32 error code so the UI can show it at the
    /// front of the one-line error banner while the log keeps full details.
    pub fn with_code(code: u32, message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            code: Some(code),
        }
    }

    pub fn with_optional_code(code: Option<u32>, message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            code,
        }
    }

    pub fn code(&self) -> Option<u32> {
        self.code
    }

    pub fn message(&self) -> &str {
        &self.message
    }
}

impl fmt::Display for CoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for CoreError {}

impl From<String> for CoreError {
    fn from(value: String) -> Self {
        Self::new(value)
    }
}

impl From<&str> for CoreError {
    fn from(value: &str) -> Self {
        Self::new(value)
    }
}

impl From<std::io::Error> for CoreError {
    fn from(value: std::io::Error) -> Self {
        let code = value.raw_os_error().and_then(|raw| u32::try_from(raw).ok());
        Self {
            message: format!("I/O error: {value}"),
            code,
        }
    }
}

impl From<serde_json::Error> for CoreError {
    fn from(value: serde_json::Error) -> Self {
        Self::new(format!("JSON error: {value}"))
    }
}

impl From<png::DecodingError> for CoreError {
    fn from(value: png::DecodingError) -> Self {
        Self::new(format!("PNG decode error: {value}"))
    }
}

pub type Result<T> = std::result::Result<T, CoreError>;
