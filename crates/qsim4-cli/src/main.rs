//! `qsim4` binary: dispatch and error boundary.
#![allow(unused)]

mod args;
mod commands;
mod files;
mod format;
mod json;
mod machine;
mod pyint;
mod repl;

use args::{Command, Parsed};
use qsim4_core::PyRandom;
use std::io::{IsTerminal, Write};
use std::panic::{catch_unwind, AssertUnwindSafe};

/// Writer that flushes every write and swallows errors (a closed pipe must not crash or panic).
struct Safe<W: Write>(W);

impl<W: Write> Write for Safe<W> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let _ = self.0.write_all(buf);
        let _ = self.0.flush();
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        let _ = self.0.flush();
        Ok(())
    }
}

pub fn panic_message(p: &(dyn std::any::Any + Send)) -> String {
    if let Some(s) = p.downcast_ref::<&str>() {
        s.to_string()
    } else if let Some(s) = p.downcast_ref::<String>() {
        s.clone()
    } else {
        "unknown panic".to_string()
    }
}

fn real_main(argv: &[String], out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    match args::parse_args(argv) {
        Parsed::Help(h) => {
            let _ = write!(out, "{}", h);
            0
        }
        Parsed::Usage(u) => {
            let _ = write!(err, "{}", u);
            2
        }
        Parsed::Command(Command::Repl { seed }) => {
            let rng = match &seed {
                Some(s) => pyint::normalize_int(s).and_then(|n| PyRandom::from_seed_text(&n)).unwrap_or_else(PyRandom::from_entropy),
                None => PyRandom::from_entropy(),
            };
            let tty = std::io::stdin().is_terminal();
            let stdin = std::io::stdin();
            let mut lock = stdin.lock();
            repl::run_repl(rng, &mut lock, out, err, tty)
        }
        Parsed::Command(Command::Machine) => {
            let stdin = std::io::stdin();
            let mut lock = stdin.lock();
            // The machine protocol must see write errors (a closed stdout ends the session),
            // so it writes to the raw stdout instead of the error-swallowing `Safe` wrapper.
            let _ = out.flush();
            let mut raw = std::io::stdout();
            machine::run_machine(&mut lock, &mut raw)
        }
        Parsed::Command(cmd) => commands::execute(&cmd, out, err),
    }
}

fn main() {
    std::panic::set_hook(Box::new(|_| {}));
    let arg0 = std::env::args_os().next().map(|a| a.to_string_lossy().into_owned()).unwrap_or_default();
    let _ = args::PROG.set(args::prog_from_arg0(&arg0));
    let argv: Vec<String> = std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
    let mut out = Safe(std::io::stdout());
    let mut err = Safe(std::io::stderr());
    let code = match catch_unwind(AssertUnwindSafe(|| real_main(&argv, &mut out, &mut err))) {
        Ok(c) => c,
        Err(p) => {
            let _ = writeln!(err, "{}: internal error: panic: {}", args::prog_name(), panic_message(&*p));
            1
        }
    };
    let _ = out.flush();
    let _ = err.flush();
    std::process::exit(code);
}
