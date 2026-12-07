//! Pure text/JSON renderers (byte-for-byte port of qsim4/cli/format.py).
use qsim4_core::{py_float_repr, py_round, State};
use qsim4_lang::RunResult;

fn ket(k: usize) -> String {
    format!("|{:04b}>", k)
}

fn num(x: f64) -> f64 {
    if x == 0.0 {
        0.0
    } else {
        x
    }
}

fn json_float(x: f64) -> String {
    if x.is_nan() {
        "NaN".to_string()
    } else if x.is_infinite() {
        if x > 0.0 { "Infinity" } else { "-Infinity" }.to_string()
    } else {
        py_float_repr(x)
    }
}

pub fn render_counts(result: &RunResult) -> String {
    let kind = if result.measured {
        "classical register c3c2c1c0"
    } else {
        "final-state sample q3q2q1q0"
    };
    let mut lines = vec![format!("shots: {}  outcomes: {}", result.shots, kind)];
    let counts = &result.counts;
    if !counts.is_empty() {
        let w = result.shots.to_string().len();
        let mx = (*counts.values().max().unwrap()).max(1);
        for (key, &c) in counts.iter() {
            let pct = if result.shots > 0 { 100.0 * c as f64 / result.shots as f64 } else { 0.0 };
            let n = (40.0 * c as f64 / mx as f64).round_ties_even() as usize;
            let bar = "#".repeat(n.max(1));
            lines.push(format!("  {}  {:>w$}  {:5.1}%  {}", key, c, pct, bar, w = w));
        }
    }
    lines.join("\n")
}

pub fn render_state(state: &State, cbits: Option<&[u8; 4]>) -> String {
    let mut lines = Vec::new();
    for (k, a) in state.iter().enumerate() {
        let p = a.re * a.re + a.im * a.im;
        if p < 1e-12 {
            continue;
        }
        let re = format!("{:+.6}", a.re).replace("-0.000000", "+0.000000");
        let im = format!("{:+.6}", a.im).replace("-0.000000", "+0.000000");
        lines.push(format!("{}  {}{}i  p={:.6}", ket(k), re, im, p));
    }
    if let Some(c) = cbits {
        let s: String = c.iter().rev().map(|b| b.to_string()).collect();
        lines.push(format!("classical: c3c2c1c0 = {}", s));
    }
    lines.join("\n")
}

pub fn render_probs(probs: &[f64; 16]) -> String {
    probs
        .iter()
        .enumerate()
        .filter(|(_, p)| **p >= 1e-12)
        .map(|(k, p)| format!("{}  {:.6}", ket(k), p))
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn render_json(result: &RunResult, with_state: bool) -> String {
    let counts: Vec<String> = result.counts.iter().map(|(k, v)| format!("\"{}\":{}", k, v)).collect();
    let probs: Vec<String> = result.probabilities.iter().map(|p| json_float(py_round(*p, 12))).collect();
    let mut s = format!(
        "{{\"shots\":{},\"counts\":{{{}}},\"measured\":{},\"probabilities\":[{}]",
        result.shots,
        counts.join(","),
        if result.measured { "true" } else { "false" },
        probs.join(",")
    );
    if with_state {
        let st: Vec<String> = result
            .final_state
            .iter()
            .map(|a| format!("[{},{}]", json_float(num(a.re)), json_float(num(a.im))))
            .collect();
        s.push_str(&format!(",\"state\":[{}]", st.join(",")));
    }
    s.push('}');
    s
}
