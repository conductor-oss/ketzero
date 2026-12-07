//! Data model of the language (S3).
use qsim4_core::{zero_state, State, DIM};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq)]
pub struct Instruction {
    pub op: String,
    pub qubits: Vec<i64>,
    pub params: Vec<f64>,
    pub cbit: Option<i64>,
    pub cond: Option<(i64, i64)>,
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Program {
    pub instructions: Vec<Instruction>,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Machine {
    pub state: State,
    pub cbits: [u8; 4],
}

pub fn new_machine() -> Machine {
    Machine { state: zero_state(), cbits: [0; 4] }
}

#[derive(Debug, Clone)]
pub struct RunResult {
    pub shots: usize,
    pub counts: BTreeMap<String, usize>,
    pub final_state: State,
    pub probabilities: [f64; DIM],
    pub measured: bool,
}
