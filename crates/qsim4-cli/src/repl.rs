//! Interactive REPL (port of qsim4/cli/repl.py).
use crate::files::load_program;
use crate::format;
use qsim4_core::{probabilities, PyRandom, QSimError};
use qsim4_lang::{new_machine, parse_line, step};
use std::io::{BufRead, Write};

const HELP: &str = "statements: GATE q.. [params]  MEASURE q -> c  MEASURE ALL  RESET q  BARRIER  IF c == v GATE ..\n:state        show amplitudes and classical register\n:probs        show outcome probabilities\n:reset        reset the machine to |0000>\n:load FILE    run a program file on the current machine (all-or-nothing)\n:help         show this help\n:quit         leave the REPL";

fn py_space(c: char) -> bool {
    c.is_whitespace() || ('\x1c'..='\x1f').contains(&c)
}

fn creg(cbits: &[u8; 4]) -> String {
    format!("c3c2c1c0 = {}{}{}{}", cbits[3], cbits[2], cbits[1], cbits[0])
}

pub fn run_repl(
    mut rng: PyRandom,
    stdin: &mut dyn BufRead,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
    tty: bool,
) -> i32 {
    let mut machine = new_machine();
    let mut n: usize = 0;

    macro_rules! out {
        ($s:expr) => {{
            let _ = stdout.write_all($s.as_bytes());
            let _ = stdout.write_all(b"\n");
            let _ = stdout.flush();
        }};
    }

    loop {
        if tty {
            let _ = stdout.write_all(b"q4> ");
            let _ = stdout.flush();
        }
        let mut raw = String::new();
        match stdin.read_line(&mut raw) {
            Ok(0) => return 0,
            Err(e) => {
                let _ = stdout.flush();
                let _ = stderr.write_all(format!("{}: internal error: UnicodeDecodeError: {}\n", crate::args::prog_name(), e).as_bytes());
                let _ = stderr.flush();
                return 1;
            }
            Ok(_) => {}
        }
        n += 1;
        let mut line: &str = &raw;
        if let Some(l) = line.strip_suffix('\n') {
            line = l;
        }
        if let Some(l) = line.strip_suffix('\r') {
            line = l;
        }
        let text = line.trim_matches(|c| matches!(c, ' ' | '\t' | '\r' | '\n' | '\x0c' | '\x0b' | '\x1c'..='\x1f'));
        if text.is_empty() {
            continue;
        }
        let res: Result<bool, QSimError> = (|| {
            if text.starts_with(':') {
                let trimmed = text.trim_start();
                let (cmd_raw, rest) = match trimmed.find(py_space) {
                    Some(i) => (&trimmed[..i], trimmed[i..].trim_matches(py_space)),
                    None => (trimmed, ""),
                };
                let cmd = cmd_raw.to_lowercase();
                let arg = rest;
                if !arg.is_empty()
                    && matches!(cmd.as_str(), ":quit" | ":state" | ":probs" | ":reset" | ":help")
                {
                    let a: String = arg.chars().take(40).collect();
                    return Err(QSimError::new(
                        "E_PARSE",
                        format!("'{}' takes no arguments, found '{}'", cmd, a),
                        format!("use {} with no arguments", cmd),
                    ));
                }
                match cmd.as_str() {
                    ":quit" => return Ok(true),
                    ":state" => out!(format::render_state(&machine.state, Some(&machine.cbits))),
                    ":probs" => out!(format::render_probs(&probabilities(&machine.state))),
                    ":reset" => {
                        machine = new_machine();
                        out!("machine reset to |0000>");
                    }
                    ":help" => out!(HELP),
                    ":load" => {
                        if arg.is_empty() {
                            return Err(QSimError::new(
                                "E_PARSE",
                                "':load' needs a file name",
                                "use :load FILE",
                            ));
                        }
                        let prog = load_program(arg)?;
                        let snap = machine.clone();
                        for ins in &prog.instructions {
                            if let Err(e) = step(&mut machine, ins, &mut rng) {
                                machine = snap;
                                return Err(e);
                            }
                        }
                        out!(format!("loaded {} instructions", prog.instructions.len()));
                    }
                    _ => {
                        return Err(QSimError::new(
                            "E_PARSE",
                            format!("unknown command '{}'", cmd),
                            "type :help for the list of commands",
                        ))
                    }
                }
                return Ok(false);
            }
            if let Some(ins) = parse_line(line, n)? {
                step(&mut machine, &ins, &mut rng)?;
                if ins.op == "MEASURE" || ins.op == "RESET" {
                    out!(creg(&machine.cbits));
                }
            }
            Ok(false)
        })();
        match res {
            Ok(true) => return 0,
            Ok(false) => {}
            Err(e) => {
                let _ = stderr.write_all(format!("{}\n", e).as_bytes());
                let _ = stderr.flush();
            }
        }
    }
}
