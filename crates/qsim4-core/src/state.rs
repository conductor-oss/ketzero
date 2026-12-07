//! State-vector helpers: zero state, measure, reset, probabilities, sample.
use crate::{rng::PyRandom, QSimError, C64, DIM, EPS, NUM_QUBITS};
use std::collections::BTreeMap;

pub type State = [C64; DIM];

pub fn zero_state() -> State {
    let mut s = [C64::ZERO; DIM];
    s[0] = C64::ONE;
    s
}

/// CPython 3.12+ `sum()` of floats (Neumaier compensated summation).
fn py_sum(xs: impl Iterator<Item = f64>) -> f64 {
    let mut f = 0.0f64;
    let mut c = 0.0f64;
    for x in xs {
        if x.is_finite() && f.is_finite() {
            let t = f + x;
            if f.abs() >= x.abs() {
                c += (f - t) + x;
            } else {
                c += (x - t) + f;
            }
            f = t;
        } else {
            f += x;
        }
    }
    if c != 0.0 && c.is_finite() {
        f += c;
    }
    f
}

/// `abs(a) ** 2`.
fn p2(a: C64) -> f64 {
    let h = a.abs();
    h * h
}

fn check_qubit(q: i64) -> Result<(), QSimError> {
    if q < 0 || q >= NUM_QUBITS as i64 {
        return Err(QSimError::new(
            "E_QUBIT_RANGE",
            format!("qubit {} is not in 0..{}", q, NUM_QUBITS - 1),
            format!("use a qubit index from 0 to {}", NUM_QUBITS - 1),
        ));
    }
    Ok(())
}

/// One `rng.random()` call; collapse + renormalise.
pub fn measure(state: &State, qubit: i64, rng: &mut PyRandom) -> Result<(u8, State), QSimError> {
    check_qubit(qubit)?;
    let bit = 1usize << qubit;
    let n = py_sum(state.iter().map(|&a| p2(a)));
    let p1 = py_sum(state.iter().enumerate().filter(|(k, _)| k & bit != 0).map(|(_, &a)| p2(a)));
    let r = rng.random();
    let mut outcome: u8 = if r * n < p1 { 1 } else { 0 };
    let mut p = if outcome == 1 { p1 } else { n - p1 };
    if p < EPS * EPS {
        outcome ^= 1;
        p = if outcome == 0 { n - p1 } else { p1 };
    }
    let scale = p.sqrt();
    let mut out = [C64::ZERO; DIM];
    for k in 0..DIM {
        if ((k & bit) != 0) == (outcome != 0) {
            out[k] = C64 { re: state[k].re / scale, im: state[k].im / scale };
        }
    }
    Ok((outcome, out))
}

/// measure, then X if the outcome is 1. One rng call.
pub fn reset(state: &State, qubit: i64, rng: &mut PyRandom) -> Result<State, QSimError> {
    let (outcome, st) = measure(state, qubit, rng)?;
    if outcome == 1 {
        let bit = 1usize << qubit;
        let mut out = st;
        for k in 0..DIM {
            out[k] = st[k ^ bit];
        }
        return Ok(out);
    }
    Ok(st)
}

pub fn probabilities(state: &State) -> [f64; DIM] {
    let mut p = [0.0f64; DIM];
    for k in 0..DIM {
        p[k] = p2(state[k]);
    }
    let t = py_sum(p.iter().copied());
    for x in p.iter_mut() {
        *x /= t;
    }
    p
}

/// Keys `q3q2q1q0`; never returns a zero-probability outcome.
pub fn sample(state: &State, shots: usize, rng: &mut PyRandom) -> BTreeMap<String, usize> {
    let probs = probabilities(state);
    let mut cum = [0.0f64; DIM];
    let mut acc = 0.0f64;
    for k in 0..DIM {
        acc += probs[k];
        cum[k] = acc;
    }
    let last = (0..DIM).rev().find(|&i| probs[i] > 0.0).unwrap_or(DIM - 1);
    let mut counts = [0usize; DIM];
    for _ in 0..shots {
        let r = rng.random();
        let k = cum.iter().take_while(|&&c| c <= r).count().min(last);
        counts[k] += 1;
    }
    let mut out = BTreeMap::new();
    for k in 0..DIM {
        if counts[k] > 0 {
            out.insert(format!("{:04b}", k), counts[k]);
        }
    }
    out
}
