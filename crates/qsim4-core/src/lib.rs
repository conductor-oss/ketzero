//! qsim4 core: errors (S1), complex numbers, gates, state (S2), Python-compatible RNG and formatting.
#![allow(unused)]

pub const NUM_QUBITS: usize = 4;
pub const DIM: usize = 16;
pub const EPS: f64 = 1e-9;

pub mod complex;
pub mod errors;
pub mod gates;
pub mod pyfmt;
pub mod rng;
pub mod state;

pub use complex::C64;
pub use errors::QSimError;
pub use gates::{apply_gate, gate_spec, GateSpec, GATES};
pub use pyfmt::{
    json_str, py_ascii, py_float_repr, py_int_text_repr, py_round, py_str_repr,
};
pub use rng::{decimal_to_words, PyRandom};
pub use state::{measure, probabilities, reset, sample, zero_state, State};
