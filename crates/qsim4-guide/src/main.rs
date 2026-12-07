//! `qsim4-guide-traces [--check] [--out PATH]`: writes `guide/assets/traces.js`.
//!
//! Port of the former `guide/tools/build_traces.py`: the output is byte for byte what Python's
//! `json.dumps(obj, sort_keys=True, separators=(",", ":"))` wrote.
use qsim4_core::{json_str, probabilities, py_float_repr, py_round, PyRandom};
use qsim4_examples::list_examples;
use qsim4_lang::{new_machine, parse, run, step};
use std::path::{Path, PathBuf};

const DEMOS: [&str; 5] = ["superposition", "interference", "phase-kickback", "entanglement", "measurement"];
const SEED: u64 = 7;
const PREFIX: &str = "window.QSIM_TRACES = ";

/// Python `str.isspace` (differs from Rust only for U+001C..U+001F).
fn py_space(c: char) -> bool {
    c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c)
}

fn py_strip(s: &str) -> &str {
    s.trim_matches(py_space)
}

/// Python `str.splitlines()`.
fn splitlines(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let b: Vec<(usize, char)> = s.char_indices().collect();
    let mut start = 0;
    let mut i = 0;
    while i < b.len() {
        let (pos, c) = b[i];
        let is_sep = matches!(
            c,
            '\n' | '\r' | '\u{0b}' | '\u{0c}' | '\u{1c}' | '\u{1d}' | '\u{1e}' | '\u{85}' | '\u{2028}' | '\u{2029}'
        );
        if is_sep {
            out.push(&s[start..pos]);
            let mut next = pos + c.len_utf8();
            if c == '\r' && i + 1 < b.len() && b[i + 1].1 == '\n' {
                i += 1;
                next += 1;
            }
            start = next;
        }
        i += 1;
    }
    if start < s.len() {
        out.push(&s[start..]);
    }
    out
}

/// Python text-mode read: universal newlines.
fn read_text(path: &Path) -> Result<String, String> {
    let s = std::fs::read_to_string(path).map_err(|e| format!("cannot read {}: {}", path.display(), e))?;
    Ok(s.replace("\r\n", "\n").replace('\r', "\n"))
}

fn r6(x: f64) -> String {
    let v = py_round(x, 6);
    py_float_repr(if v == 0.0 { 0.0 } else { v })
}

fn float_list(xs: impl Iterator<Item = String>) -> String {
    format!("[{}]", xs.collect::<Vec<_>>().join(","))
}

struct Meta<'a> {
    name: &'a str,
    kind: &'a str,
    title: &'a str,
    problem: &'a str,
    source: &'a str,
    shots: usize,
    seed: u64,
}

fn frame_json(
    m: &qsim4_lang::Machine,
    ins: Option<&qsim4_lang::Instruction>,
    text: &str,
    measured: &[(i64, i64, u8)],
    skipped: bool,
) -> String {
    let amps = float_list(m.state.iter().map(|a| format!("[{},{}]", r6(a.re), r6(a.im))));
    let probs = float_list(probabilities(&m.state).iter().map(|p| r6(*p)));
    let ints = |v: &[i64]| format!("[{}]", v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(","));
    let measured_json = format!(
        "[{}]",
        measured
            .iter()
            .map(|(q, c, b)| format!("{{\"bit\":{},\"cbit\":{},\"qubit\":{}}}", b, c, q))
            .collect::<Vec<_>>()
            .join(",")
    );
    let cbits = format!("[{}]", m.cbits.iter().map(|c| c.to_string()).collect::<Vec<_>>().join(","));
    let (line, op, qubits, params) = match ins {
        Some(i) => (
            i.line.to_string(),
            json_str(&i.op),
            ints(&i.qubits),
            float_list(i.params.iter().map(|p| py_float_repr(*p))),
        ),
        None => ("0".to_string(), "null".to_string(), "[]".to_string(), "[]".to_string()),
    };
    format!(
        "{{\"amps\":{},\"cbits\":{},\"line\":{},\"measured\":{},\"op\":{},\"params\":{},\"probs\":{},\"qubits\":{},\"skipped\":{},\"text\":{}}}",
        amps, cbits, line, measured_json, op, params, probs, qubits, skipped, json_str(text)
    )
}

fn trace(meta: &Meta) -> Result<String, String> {
    let prog = parse(meta.source, &format!("{}.q4", meta.name)).map_err(|e| format!("{}: {}", meta.name, e))?;
    let lines = splitlines(meta.source);
    let mut m = new_machine();
    let mut rng = PyRandom::from_u64(SEED);
    let mut frames = vec![frame_json(&m, None, "start", &[], false)];
    for ins in &prog.instructions {
        let before = m.cbits;
        let skipped = match ins.cond {
            Some((c, v)) => before.get(c as usize).map_or(false, |b| *b as i64 != v),
            None => false,
        };
        step(&mut m, ins, &mut rng).map_err(|e| format!("{}: {}", meta.name, e))?;
        let mut measured = Vec::new();
        if ins.op == "MEASURE" {
            match ins.cbit {
                None => {
                    for q in &ins.qubits {
                        measured.push((*q, *q, m.cbits[*q as usize]));
                    }
                }
                Some(c) => measured.push((ins.qubits[0], c, m.cbits[c as usize])),
            }
        }
        let raw = lines.get(ins.line.wrapping_sub(1)).copied().unwrap_or("");
        let text = py_strip(raw.split('#').next().unwrap_or(""));
        frames.push(frame_json(&m, Some(ins), text, &measured, skipped));
    }
    let res = run(&prog, meta.shots as i64, PyRandom::from_u64(meta.seed)).map_err(|e| format!("{}: {}", meta.name, e))?;
    let counts = res
        .counts
        .iter()
        .map(|(k, v)| format!("{}:{}", json_str(k), v))
        .collect::<Vec<_>>()
        .join(",");
    Ok(format!(
        "{{\"counts\":{{{}}},\"frames\":[{}],\"kind\":{},\"measured\":{},\"name\":{},\"problem\":{},\"shots\":{},\"source\":{},\"title\":{}}}",
        counts,
        frames.join(","),
        json_str(meta.kind),
        res.measured,
        json_str(meta.name),
        json_str(meta.problem),
        meta.shots,
        json_str(meta.source),
        json_str(meta.title)
    ))
}

/// Programs as (name, json), sorted by name (code point order).
fn build_programs(root: &Path) -> Result<Vec<(String, String)>, String> {
    let mut progs: Vec<(String, String)> = Vec::new();
    for ex in list_examples() {
        let src = read_text(&ex.path)?;
        let j = trace(&Meta {
            name: ex.name,
            kind: "example",
            title: ex.title,
            problem: ex.problem,
            source: &src,
            shots: ex.shots,
            seed: ex.seed,
        })?;
        progs.push((ex.name.to_string(), j));
    }
    for name in DEMOS {
        let src = read_text(&root.join("guide").join("demos").join(format!("{}.q4", name)))?;
        let first = splitlines(&src).first().copied().unwrap_or("");
        let problem = match first.strip_prefix("# ") {
            Some(rest) => rest.to_string(),
            None => py_strip(first.trim_start_matches('#')).to_string(),
        };
        let j = trace(&Meta { name, kind: "demo", title: name, problem: &problem, source: &src, shots: 1000, seed: 7 })?;
        progs.push((name.to_string(), j));
    }
    progs.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(progs)
}

fn find_root() -> PathBuf {
    let is_root = |p: &Path| p.join("guide").join("demos").is_dir() && p.join("examples").is_dir();
    if let Ok(cwd) = std::env::current_dir() {
        let mut p: Option<&Path> = Some(cwd.as_path());
        while let Some(d) = p {
            if is_root(d) {
                return d.to_path_buf();
            }
            p = d.parent();
        }
    }
    let m = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
    m.canonicalize().unwrap_or(m)
}

fn usage() -> &'static str {
    "usage: qsim4-guide-traces [--check] [--out PATH]"
}

fn real_main() -> i32 {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut check = false;
    let mut out: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        if a == "--check" {
            check = true;
        } else if a == "--out" {
            i += 1;
            match args.get(i) {
                Some(v) => out = Some(v.clone()),
                None => {
                    eprintln!("{}\nqsim4-guide-traces: error: argument --out: expected one argument", usage());
                    return 2;
                }
            }
        } else if let Some(v) = a.strip_prefix("--out=") {
            out = Some(v.to_string());
        } else if a == "-h" || a == "--help" {
            println!("{}", usage());
            return 0;
        } else {
            eprintln!("{}\nqsim4-guide-traces: error: unrecognized arguments: {}", usage(), a);
            return 2;
        }
        i += 1;
    }
    let root = find_root();
    let out_path: PathBuf = match &out {
        Some(p) => PathBuf::from(p),
        None => root.join("guide").join("assets").join("traces.js"),
    };
    let progs = match build_programs(&root) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("qsim4-guide-traces: {}", e);
            return 1;
        }
    };
    let body = progs
        .iter()
        .map(|(n, j)| format!("{}:{}", json_str(n), j))
        .collect::<Vec<_>>()
        .join(",");
    let text = format!("{}{{\"programs\":{{{}}},\"seed\":{},\"version\":1}};\n", PREFIX, body, SEED);
    let shown = out_path.display();
    if check {
        let cur = std::fs::read(&out_path).ok().and_then(|b| String::from_utf8(b).ok());
        match cur {
            Some(c) if c == text => {
                println!("traces.js up to date");
                0
            }
            Some(c) => {
                let bad = progs
                    .iter()
                    .find(|(n, j)| !c.contains(&format!("{}:{}", json_str(n), j)))
                    .map(|(n, _)| format!("program '{}' differs", n))
                    .unwrap_or_else(|| "the file differs outside the programs".to_string());
                println!("{} is out of date ({}): run `cargo run --release -q -p qsim4-guide`", shown, bad);
                1
            }
            None => {
                println!("{} is missing or unreadable: run `cargo run --release -q -p qsim4-guide`", shown);
                1
            }
        }
    } else {
        if let Some(parent) = out_path.parent() {
            if !parent.as_os_str().is_empty() {
                let _ = std::fs::create_dir_all(parent);
            }
        }
        match std::fs::write(&out_path, text.as_bytes()) {
            Ok(()) => {
                println!("wrote {}", shown);
                0
            }
            Err(e) => {
                eprintln!("qsim4-guide-traces: cannot write {}: {}", shown, e);
                1
            }
        }
    }
}

fn main() {
    std::process::exit(real_main());
}
