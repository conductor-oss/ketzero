//! S1: the shared error type. `Display` is exactly qsim4/errors.py `__str__`.
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub struct QSimError {
    pub code: String,
    pub message: String,
    pub hint: String,
    pub line: Option<usize>,
    pub col: Option<usize>,
}

impl QSimError {
    pub fn new(code: &str, message: impl Into<String>, hint: impl Into<String>) -> Self {
        let hint = hint.into();
        assert!(!hint.is_empty(), "QSimError requires a non-empty hint");
        QSimError {
            code: code.to_string(),
            message: message.into(),
            hint,
            line: None,
            col: None,
        }
    }

    pub fn at(mut self, line: usize, col: usize) -> Self {
        self.line = Some(line);
        self.col = Some(col);
        self
    }
}

impl fmt::Display for QSimError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match (self.line, self.col) {
            (None, _) => {}
            (Some(l), None) => write!(f, "line {}: ", l)?,
            (Some(l), Some(c)) => write!(f, "line {}, col {}: ", l, c)?,
        }
        write!(f, "{}: {}\n  hint: {}", self.code, self.message, self.hint)
    }
}

impl std::error::Error for QSimError {}
