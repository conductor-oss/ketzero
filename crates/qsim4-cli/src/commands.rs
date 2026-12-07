//! `run` and `examples` commands.
use crate::args::{Command, RunOpts};
use crate::files::load_program;
use crate::format;
use qsim4_core::{py_str_repr, PyRandom, QSimError};
use qsim4_lang::Program;
use std::io::Write;
use std::panic::{catch_unwind, AssertUnwindSafe};

fn is_py_space(c: char) -> bool {
    c.is_whitespace()
}

/// Python `int(str(value).strip())` for ASCII digits (underscores between digits allowed), saturating to i64.
fn py_int_saturating(value: &str) -> Option<i64> {
    let s = value.trim_matches(is_py_space);
    let (neg, digits) = match s.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, s.strip_prefix('+').unwrap_or(s)),
    };
    if digits.is_empty() || digits.starts_with('_') || digits.ends_with('_') || digits.contains("__") {
        return None;
    }
    if !digits.bytes().all(|b| b.is_ascii_digit() || b == b'_') {
        return None;
    }
    let clean: String = digits.chars().filter(|c| *c != '_').collect();
    if clean.len() > 4300 {
        return None; // CPython: int() refuses more than 4300 digits (ValueError)
    }
    let trimmed = clean.trim_start_matches('0');
    let mag: Option<u64> = if trimmed.is_empty() {
        Some(0)
    } else if trimmed.len() > 19 {
        None
    } else {
        trimmed.parse::<u64>().ok()
    };
    Some(match (mag, neg) {
        (Some(m), false) => i64::try_from(m).unwrap_or(i64::MAX),
        (Some(m), true) => {
            if m > (i64::MAX as u64) + 1 { i64::MIN } else { (m as i128 * -1) as i64 }
        }
        (None, false) => i64::MAX,
        (None, true) => i64::MIN,
    })
}

fn parse_shots(value: &Option<String>, default: i64) -> Result<i64, QSimError> {
    match value {
        None => Ok(default),
        Some(v) => crate::pyint::normalize_int(v).and_then(|n| py_int_saturating(&n)).ok_or_else(|| {
            QSimError::new(
                "E_SHOTS",
                format!("shots must be an integer, got {}", py_str_repr(v)),
                "use an integer from 1 to 100000",
            )
        }),
    }
}

fn make_rng(seed: &Option<String>) -> PyRandom {
    match seed {
        Some(s) => crate::pyint::normalize_int(s).and_then(|n| PyRandom::from_seed_text(&n)).unwrap_or_else(PyRandom::from_entropy),
        None => PyRandom::from_entropy(),
    }
}

fn execute_program(
    program: &Program,
    opts: &RunOpts,
    default_shots: i64,
    header: Option<String>,
    stdout: &mut dyn Write,
) -> Result<i32, QSimError> {
    let shots = parse_shots(&opts.shots, default_shots)?;
    let result = qsim4_lang::run(program, shots, make_rng(&opts.seed))?;
    if opts.json {
        let _ = writeln!(stdout, "{}", format::render_json(&result, opts.state));
        return Ok(0);
    }
    if let Some(h) = header {
        let _ = writeln!(stdout, "{}", h);
    }
    let _ = writeln!(stdout, "{}", format::render_counts(&result));
    if opts.state {
        let _ = writeln!(stdout);
        let _ = writeln!(stdout, "{}", format::render_state(&result.final_state, None));
    }
    Ok(0)
}

fn dispatch(cmd: &Command, stdout: &mut dyn Write) -> Result<i32, QSimError> {
    match cmd {
        Command::Run { file, opts } => {
            let program = load_program(file)?;
            execute_program(&program, opts, 1024, None, stdout)
        }
        Command::ExamplesList => {
            for ex in qsim4_examples::list_examples() {
                let _ = writeln!(stdout, "{:<14}{:>6}  {}", ex.name, ex.shots, ex.title);
            }
            Ok(0)
        }
        Command::ExamplesRun { name, opts } => {
            let ex = qsim4_examples::get_example(name)?;
            let program = load_program(&ex.path.to_string_lossy())?;
            let header = if opts.json { None } else { Some(format!("{}\n{}\n", ex.title, ex.problem)) };
            execute_program(&program, opts, ex.shots as i64, header, stdout)
        }
        Command::ExamplesCheck => {
            let exs = qsim4_examples::list_examples();
            let mut passed = 0;
            for ex in &exs {
                let (ok, msg) = match catch_unwind(AssertUnwindSafe(|| qsim4_examples::check_example(ex))) {
                    Ok(r) => r,
                    Err(p) => (false, format!("panic: {}", crate::panic_message(&*p))),
                };
                if ok {
                    passed += 1;
                    let _ = writeln!(stdout, "PASS {}", ex.name);
                } else {
                    let _ = writeln!(stdout, "FAIL {}: {}", ex.name, msg);
                }
            }
            let _ = writeln!(stdout, "{}/{} passed", passed, exs.len());
            Ok(if passed == exs.len() { 0 } else { 1 })
        }
        Command::Repl { .. } | Command::Machine => Ok(0),
    }
}

/// Executes a non-REPL, non-machine command; returns the exit code.
pub fn execute(cmd: &Command, stdout: &mut dyn Write, stderr: &mut dyn Write) -> i32 {
    match dispatch(cmd, stdout) {
        Ok(code) => code,
        Err(e) => {
            let _ = writeln!(stderr, "{}", e);
            2
        }
    }
}
