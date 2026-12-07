//! File loading shared by `run`, `examples run` and `:load`.
use qsim4_core::{py_ascii, QSimError};
use qsim4_lang::Program;

fn io_reason(e: &std::io::Error) -> String {
    let s = e.to_string();
    match s.rfind(" (os error ") {
        Some(p) => s[..p].to_string(),
        None => s,
    }
}

/// Python's `UnicodeDecodeError` text for an invalid UTF-8 byte sequence.
fn utf8_reason(bytes: &[u8], e: &std::str::Utf8Error) -> String {
    let start = e.valid_up_to();
    let (end, why) = match e.error_len() {
        Some(n) => {
            let b = bytes[start];
            let why = if (0x80..=0xC1).contains(&b) || b >= 0xF5 {
                "invalid start byte"
            } else {
                "invalid continuation byte"
            };
            (start + n, why)
        }
        None => (bytes.len(), "unexpected end of data"),
    };
    if end - start == 1 {
        format!("'utf-8' codec can't decode byte 0x{:02x} in position {}: {}", bytes[start], start, why)
    } else {
        format!("'utf-8' codec can't decode bytes in position {}-{}: {}", start, end - 1, why)
    }
}

fn file_error(path: &str, reason: &str) -> QSimError {
    let a = py_ascii(path);
    let shown = if a.len() >= 2 { &a[1..a.len() - 1] } else { &a[..] };
    let reason: String = reason
        .chars()
        .map(|c| if c.is_ascii() { c.to_string() } else { py_ascii(&c.to_string()).trim_matches(|x| x == '\'' || x == '"').to_string() })
        .collect();
    QSimError::new(
        "E_FILE",
        format!("cannot read '{}': {}", shown, reason),
        format!("check the path, or run `{} examples list` for built-in programs", crate::args::prog_name()),
    )
}

/// E_FILE on any read or UTF-8 error.
pub fn load_program(path: &str) -> Result<Program, QSimError> {
    if path.contains('\0') {
        return Err(file_error(path, "embedded null byte"));
    }
    let bytes = std::fs::read(path).map_err(|e| file_error(path, &io_reason(&e)))?;
    let text = match std::str::from_utf8(&bytes) {
        Ok(t) => t,
        Err(e) => return Err(file_error(path, &utf8_reason(&bytes, &e))),
    };
    qsim4_lang::parse(text, path)
}
