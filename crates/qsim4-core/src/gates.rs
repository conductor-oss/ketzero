//! Gate table and `apply_gate` (design/core.md).
use crate::{py_float_repr, py_str_repr, QSimError, State, C64, DIM, NUM_QUBITS};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GateSpec {
    pub name: &'static str,
    pub n_qubits: usize,
    pub n_params: usize,
}

const fn g(name: &'static str, n_qubits: usize, n_params: usize) -> GateSpec {
    GateSpec { name, n_qubits, n_params }
}

pub static GATES: [GateSpec; 25] = [
    g("I", 1, 0), g("X", 1, 0), g("Y", 1, 0), g("Z", 1, 0), g("H", 1, 0),
    g("S", 1, 0), g("SDG", 1, 0), g("T", 1, 0), g("TDG", 1, 0), g("SX", 1, 0),
    g("RX", 1, 1), g("RY", 1, 1), g("RZ", 1, 1), g("P", 1, 1), g("U", 1, 3),
    g("CX", 2, 0), g("CY", 2, 0), g("CZ", 2, 0), g("CH", 2, 0), g("SWAP", 2, 0),
    g("CP", 2, 1), g("CRZ", 2, 1),
    g("CCX", 3, 0), g("CSWAP", 3, 0), g("CCZ", 3, 0),
];

/// Case-insensitive lookup.
pub fn gate_spec(name: &str) -> Option<&'static GateSpec> {
    let up = name.to_uppercase();
    GATES.iter().find(|s| s.name == up)
}

/// A matrix entry: real entries scale amplitudes component-wise (Python 3.14 mixed mode),
/// complex entries use the full complex product.
#[derive(Clone, Copy)]
enum E {
    R(f64),
    C(C64),
}

impl E {
    fn mul(self, a: C64) -> C64 {
        match self {
            E::R(f) => a.scale(f),
            E::C(c) => c * a,
        }
    }
}

type M = [[E; 2]; 2];

const R2: f64 = 0.7071067811865476;
const I_POS: C64 = C64 { re: 0.0, im: 1.0 };
const I_NEG: C64 = C64 { re: -0.0, im: -1.0 };

/// `cmath.exp(z)` for finite z (the real part is always +-0 here).
fn cexp(z: C64) -> C64 {
    let l = z.re.exp();
    C64 { re: l * z.im.cos(), im: l * z.im.sin() }
}

/// `exp(1j * x)`: `1j * x` is (0.0*x, 1.0*x) in mixed mode.
fn eix(x: f64) -> C64 {
    cexp(C64 { re: 0.0 * x, im: 1.0 * x })
}

fn m_p(lam: f64) -> M {
    [[E::R(1.0), E::R(0.0)], [E::R(0.0), E::C(eix(lam))]]
}

fn m_rx(t: f64) -> M {
    let (c, s) = ((t / 2.0).cos(), (t / 2.0).sin());
    let ms = I_NEG.scale(s);
    [[E::R(c), E::C(ms)], [E::C(ms), E::R(c)]]
}

fn m_ry(t: f64) -> M {
    let (c, s) = ((t / 2.0).cos(), (t / 2.0).sin());
    [[E::R(c), E::R(-s)], [E::R(s), E::R(c)]]
}

fn m_rz(t: f64) -> M {
    // exp(-1j * t / 2), exp(1j * t / 2)
    let a = I_NEG.scale(t);
    let lo = cexp(C64 { re: a.re / 2.0, im: a.im / 2.0 });
    let b = I_POS.scale(t);
    let hi = cexp(C64 { re: b.re / 2.0, im: b.im / 2.0 });
    [[E::C(lo), E::R(0.0)], [E::R(0.0), E::C(hi)]]
}

fn m_u(t: f64, ph: f64, lam: f64) -> M {
    let (c, s) = ((t / 2.0).cos(), (t / 2.0).sin());
    let el = eix(lam);
    let ep = eix(ph);
    let m01 = C64 { re: -el.re, im: -el.im }.scale(s);
    let m10 = ep.scale(s);
    let m11 = (ep * el).scale(c);
    [[E::R(c), E::C(m01)], [E::C(m10), E::C(m11)]]
}

const fn real(a: f64, b: f64, c: f64, d: f64) -> M {
    [[E::R(a), E::R(b)], [E::R(c), E::R(d)]]
}

const fn diag_c(c: C64) -> M {
    [[E::R(1.0), E::R(0.0)], [E::R(0.0), E::C(c)]]
}

/// (controls, targets) of a gate name (upper case, known).
fn shape(name: &str) -> (usize, usize) {
    match name {
        "CX" | "CY" | "CZ" | "CH" | "CP" | "CRZ" => (1, 1),
        "SWAP" => (0, 2),
        "CCX" | "CCZ" => (2, 1),
        "CSWAP" => (1, 2),
        _ => (0, 1),
    }
}

/// Single-target matrix of a gate (None for the SWAP family).
fn matrix(name: &str, p: &[f64]) -> Option<M> {
    let x = real(0.0, 1.0, 1.0, 0.0);
    let y: M = [[E::R(0.0), E::C(I_NEG)], [E::C(I_POS), E::R(0.0)]];
    let z = real(1.0, 0.0, 0.0, -1.0);
    let h = real(R2, R2, R2, -R2);
    Some(match name {
        "I" => real(1.0, 0.0, 0.0, 1.0),
        "X" | "CX" | "CCX" => x,
        "Y" | "CY" => y,
        "Z" | "CZ" | "CCZ" => z,
        "H" | "CH" => h,
        "S" => diag_c(I_POS),
        "SDG" => diag_c(I_NEG),
        "T" => m_p(std::f64::consts::PI / 4.0),
        "TDG" => m_p(-std::f64::consts::PI / 4.0),
        "SX" => {
            let a = C64 { re: 0.5, im: 0.5 };
            let b = C64 { re: 0.5, im: -0.5 };
            [[E::C(a), E::C(b)], [E::C(b), E::C(a)]]
        }
        "RX" => m_rx(p[0]),
        "RY" => m_ry(p[0]),
        "RZ" | "CRZ" => m_rz(p[0]),
        "P" | "CP" => m_p(p[0]),
        "U" => m_u(p[0], p[1], p[2]),
        _ => return None,
    })
}

fn safe_f(x: f64) -> String {
    py_float_repr(x)
}

/// Order: E_UNKNOWN_GATE -> E_ARITY -> E_QUBIT_RANGE -> E_DUP_QUBIT -> E_PARAM.
pub fn apply_gate(
    state: &State,
    name: &str,
    qubits: &[i64],
    params: &[f64],
) -> Result<State, QSimError> {
    let spec = match gate_spec(name) {
        Some(s) => s,
        None => {
            let names: Vec<&str> = GATES.iter().map(|s| s.name).collect();
            return Err(QSimError::new(
                "E_UNKNOWN_GATE",
                format!("unknown gate {}", py_str_repr(name)),
                format!("use one of: {}", names.join(" ")),
            ));
        }
    };
    let key = spec.name;
    if qubits.len() != spec.n_qubits || params.len() != spec.n_params {
        return Err(QSimError::new(
            "E_ARITY",
            format!(
                "{} expects {} qubit(s) and {} parameter(s), got {} and {}",
                key, spec.n_qubits, spec.n_params, qubits.len(), params.len()
            ),
            format!(
                "give {} exactly {} qubit(s) and {} parameter(s)",
                key, spec.n_qubits, spec.n_params
            ),
        ));
    }
    for &q in qubits {
        if q < 0 || q >= NUM_QUBITS as i64 {
            return Err(QSimError::new(
                "E_QUBIT_RANGE",
                format!("qubit {} is not in 0..{}", q, NUM_QUBITS - 1),
                format!("use qubit indices 0 to {}", NUM_QUBITS - 1),
            ));
        }
    }
    for i in 0..qubits.len() {
        for j in 0..i {
            if qubits[i] == qubits[j] {
                return Err(QSimError::new(
                    "E_DUP_QUBIT",
                    format!("{} uses the same qubit twice", key),
                    "give each qubit at most once per gate",
                ));
            }
        }
    }
    for &p in params {
        if !p.is_finite() {
            return Err(QSimError::new(
                "E_PARAM",
                format!("parameter {} is not a finite number", safe_f(p)),
                "use finite numbers such as 1.5 or pi/2",
            ));
        }
    }
    let (nc, _nt) = shape(key);
    let mut cmask = 0usize;
    for &c in &qubits[..nc] {
        cmask |= 1usize << c;
    }
    let targets = &qubits[nc..];
    let a = *state;
    let mut out = a;
    match matrix(key, params) {
        Some(m) => {
            let bit = 1usize << targets[0];
            for k in 0..DIM {
                if k & bit != 0 || (k & cmask) != cmask {
                    continue;
                }
                let j = k | bit;
                out[k] = m[0][0].mul(a[k]) + m[0][1].mul(a[j]);
                out[j] = m[1][0].mul(a[k]) + m[1][1].mul(a[j]);
            }
        }
        None => {
            let ba = 1usize << targets[0];
            let bb = 1usize << targets[1];
            for k in 0..DIM {
                if (k & ba) != 0 && (k & bb) == 0 && (k & cmask) == cmask {
                    let j = k ^ ba ^ bb;
                    out[k] = a[j];
                    out[j] = a[k];
                }
            }
        }
    }
    Ok(out)
}
