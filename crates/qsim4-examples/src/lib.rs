//! The twelve example programs (S5), ported from qsim4/examples_registry.py.
use qsim4_core::{py_ascii, py_float_repr, PyRandom, QSimError};
use qsim4_lang::{parse, run};
use std::collections::BTreeSet;
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct Example {
    pub name: &'static str,
    pub title: &'static str,
    pub problem: &'static str,
    pub path: PathBuf,
    pub shots: usize,
    pub seed: u64,
    pub expect: Vec<(&'static str, f64)>,
    pub tolerance: f64,
}

/// `$QSIM4_EXAMPLES_DIR`, else `<CARGO_MANIFEST_DIR>/../../examples` if it exists, else `<exe dir>/examples`.
pub fn examples_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("QSIM4_EXAMPLES_DIR") {
        if !d.is_empty() {
            return PathBuf::from(d);
        }
    }
    let p = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples"));
    if p.is_dir() {
        return p.canonicalize().unwrap_or(p);
    }
    let exe = std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(|d| d.to_path_buf()))
        .unwrap_or_default();
    exe.join("examples")
}

const KEYS16: [&str; 16] = [
    "0000", "0001", "0010", "0011", "0100", "0101", "0110", "0111", "1000", "1001", "1010",
    "1011", "1100", "1101", "1110", "1111",
];

fn uniform(keys: &[&'static str]) -> Vec<(&'static str, f64)> {
    keys.iter().map(|k| (*k, 1.0 / keys.len() as f64)).collect()
}

pub fn list_examples() -> Vec<Example> {
    let dir = examples_dir();
    let ex = |name: &'static str,
              title: &'static str,
              problem: &'static str,
              seed: u64,
              expect: Vec<(&'static str, f64)>,
              stat: bool| {
        let p = dir.join(format!("{name}.q4"));
        let path = p.canonicalize().unwrap_or(p);
        Example {
            name,
            title,
            problem,
            path,
            shots: if stat { 4000 } else { 1000 },
            seed,
            expect,
            tolerance: if stat { 0.04 } else { 0.0 },
        }
    };
    let mut g3: Vec<(&'static str, f64)> = KEYS16[..8].iter().map(|k| (*k, 1.0 / 128.0)).collect();
    for e in g3.iter_mut() {
        if e.0 == "0101" {
            e.1 = 121.0 / 128.0;
        }
    }
    vec![
        ex("bell", "Bell state", "Entangle two qubits into (|00>+|11>)/sqrt2.", 1,
            vec![("0000", 0.5), ("0011", 0.5)], true),
        ex("ghz4", "4-qubit GHZ state", "Entangle all four qubits into (|0000>+|1111>)/sqrt2.", 2,
            vec![("0000", 0.5), ("1111", 0.5)], true),
        ex("qrng", "Quantum random number generator", "Produce a uniformly random 4-bit number.", 3,
            uniform(&KEYS16), true),
        ex("superdense", "Superdense coding", "Send two classical bits (11) through one qubit using a shared Bell pair.", 4,
            vec![("0011", 1.0)], false),
        ex("teleport", "Quantum teleportation", "Teleport the state RY(pi/3)|0> from qubit 0 to qubit 2 using measurement and classical corrections.", 5,
            uniform(&["0000", "0001", "0010", "0011"]), true),
        ex("deutsch-jozsa", "Deutsch-Jozsa", "Decide whether a 3-bit oracle f is constant or balanced with one query; a nonzero input register means balanced.", 6,
            uniform(&["0100", "0101", "0110", "0111"]), true),
        ex("bernstein-vazirani", "Bernstein-Vazirani", "Recover the hidden string s=101 with a single oracle query.", 7,
            vec![("0101", 1.0)], false),
        ex("grover2", "Grover search, 2 qubits", "Find the marked item |10> among 4 with one Grover iteration.", 8,
            vec![("0010", 1.0)], false),
        ex("grover3", "Grover search, 3 qubits", "Find the marked item |101> among 8 with two Grover iterations.", 9,
            g3, true),
        ex("qft4", "QFT addition", "Add 3 to 5 in Fourier space using the 4-qubit quantum Fourier transform (Draper adder).", 10,
            vec![("1000", 1.0)], false),
        ex("phase-estimation", "Quantum phase estimation", "Estimate the eigenphase 1/8 of the T gate with 3 counting qubits.", 11,
            vec![("0001", 1.0)], false),
        ex("full-adder", "Reversible full adder", "Compute the sum and carry of all eight (a,b,cin) inputs in superposition.", 12,
            uniform(&["0000", "0101", "0110", "1011", "0100", "1001", "1010", "1111"]), true),
    ]
}

pub fn get_example(name: &str) -> Result<Example, QSimError> {
    let all = list_examples();
    if let Some(e) = all.iter().find(|e| e.name == name) {
        return Ok(e.clone());
    }
    let names: Vec<&str> = all.iter().map(|e| e.name).collect();
    Err(QSimError::new(
        "E_EXAMPLE",
        format!("unknown example '{name}'"),
        format!("choose one of: {}", names.join(", ")),
    ))
}

fn check_inner(ex: &Example) -> (bool, String) {
    let shown = py_ascii(&ex.path.to_string_lossy());
    let shown = shown.trim_matches(|c| c == '\'' || c == '"').to_string();
    let bytes = match std::fs::read(&ex.path) {
        Ok(b) => b,
        Err(e) => {
            let reason = e.to_string();
            let reason = reason.split(" (os error").next().unwrap_or("").to_string();
            return (false, format!("E_FILE: cannot read {shown}: {}", py_ascii(&reason).trim_matches(|c| c == '\'' || c == '"')));
        }
    };
    let text = match String::from_utf8(bytes) {
        Ok(t) => t,
        Err(e) => {
            let u = e.utf8_error();
            let pos = u.valid_up_to();
            let bytes = e.as_bytes();
            let b = bytes[pos];
            let (end, why) = match u.error_len() {
                Some(n) => {
                    let why = if (0x80..=0xC1).contains(&b) || b >= 0xF5 {
                        "invalid start byte"
                    } else {
                        "invalid continuation byte"
                    };
                    (pos + n, why)
                }
                None => (bytes.len(), "unexpected end of data"),
            };
            let detail = if end - pos == 1 {
                format!("byte 0x{b:02x} in position {pos}")
            } else {
                format!("bytes in position {pos}-{}", end - 1)
            };
            return (false, format!(
                "E_FILE: cannot read {shown}: 'utf-8' codec can't decode {detail}: {why}"
            ));
        }
    };
    let res = match parse(&text, &ex.path.to_string_lossy())
        .and_then(|p| run(&p, ex.shots as i64, PyRandom::from_u64(ex.seed)))
    {
        Ok(r) => r,
        Err(e) => return (false, e.to_string()),
    };
    let mut keys: BTreeSet<String> = ex.expect.iter().map(|(k, _)| k.to_string()).collect();
    keys.extend(res.counts.keys().cloned());
    let mut devs: Vec<(f64, String, f64, f64)> = Vec::new();
    for k in keys {
        let got = *res.counts.get(&k).unwrap_or(&0) as f64 / ex.shots as f64;
        let exp = ex.expect.iter().find(|(n, _)| *n == k).map(|x| x.1).unwrap_or(0.0);
        devs.push(((got - exp).abs(), k, got, exp));
    }
    // Python: sort by (dev, key, got) descending
    devs.sort_by(|a, b| {
        b.0.partial_cmp(&a.0)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| b.1.cmp(&a.1))
    });
    let lim = ex.tolerance + 1e-12;
    if !devs.is_empty() && devs[0].0 > lim {
        let bad: Vec<String> = devs
            .iter()
            .take(3)
            .filter(|d| d.0 > lim)
            .map(|(_, k, g, e)| format!("{k}: expected {}, got {}", py_float_repr(*e), py_float_repr(*g)))
            .collect();
        return (false, bad.join("; "));
    }
    let max = devs.first().map(|d| d.0).unwrap_or(0.0);
    (true, format!("ok: {} outcomes, max deviation {:.4}", devs.len(), max))
}

/// Never panics; union-of-keys rule.
pub fn check_example(ex: &Example) -> (bool, String) {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| check_inner(ex))) {
        Ok(r) => r,
        Err(_) => (false, "internal error: panic".to_string()),
    }
}
