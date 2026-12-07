//! `step` and `run` (port of qsim4/lang/interp.py).
use crate::model::{new_machine, Instruction, Machine, Program, RunResult};
use qsim4_core::{
    apply_gate, measure, probabilities, reset, sample, PyRandom, QSimError, NUM_QUBITS,
};
use std::collections::BTreeMap;

fn bad(code: &str, msg: impl Into<String>, hint: impl Into<String>) -> QSimError {
    QSimError::new(code, msg, hint)
}

fn check_cbit(c: i64) -> Result<(), QSimError> {
    if (0..NUM_QUBITS as i64).contains(&c) {
        Ok(())
    } else {
        Err(bad(
            "E_CBIT_RANGE",
            format!("classical bit {} is not in 0..3", c),
            "use a classical bit from 0 to 3",
        ))
    }
}

fn validate_cond(cond: (i64, i64)) -> Result<(), QSimError> {
    let (c, v) = cond;
    check_cbit(c)?;
    if v != 0 && v != 1 {
        return Err(bad("E_PARSE", "IF condition value must be 0 or 1", "v is 0 or 1"));
    }
    Ok(())
}

/// Atomic: on error the machine is unchanged and the rng is not used.
pub fn step(m: &mut Machine, ins: &Instruction, rng: &mut PyRandom) -> Result<(), QSimError> {
    match step_inner(m, ins, rng) {
        Ok(()) => Ok(()),
        Err(mut e) => {
            if e.line.is_none() && ins.line != 0 {
                e.line = Some(ins.line);
            }
            Err(e)
        }
    }
}

fn step_inner(m: &mut Machine, ins: &Instruction, rng: &mut PyRandom) -> Result<(), QSimError> {
    let op = ins.op.to_uppercase();
    let op = op.as_str();
    let mut state = m.state.clone();
    let mut cbits = m.cbits;
    // Work on a copy of the rng so that an error leaves the caller's rng untouched.
    let mut local_rng = rng.clone();

    if matches!(op, "BARRIER" | "MEASURE" | "RESET") {
        if ins.cond.is_some() {
            return Err(bad("E_PARSE", format!("{} cannot be conditional", op), "IF only guards a gate"));
        }
        if !ins.params.is_empty() {
            return Err(bad(
                "E_ARITY",
                format!("{} takes no parameters", op),
                format!("write `{}` without parameters", op),
            ));
        }
    }
    if op == "BARRIER" {
        if !ins.qubits.is_empty() || ins.cbit.is_some() {
            return Err(bad("E_PARSE", "BARRIER takes no operands", "write `BARRIER` alone"));
        }
        return Ok(());
    }
    if op != "MEASURE" && ins.cbit.is_some() {
        return Err(bad(
            "E_PARSE",
            format!("{} takes no classical bit", op),
            "only MEASURE has a target bit",
        ));
    }
    if op == "MEASURE" {
        if let Some(cb) = ins.cbit {
            check_cbit(cb)?; // cbit is checked before the qubit
            if ins.qubits.len() != 1 {
                return Err(bad("E_ARITY", "MEASURE takes 1 qubit", "write `MEASURE q -> c`"));
            }
            let (bit, st) = measure(&state, ins.qubits[0], &mut local_rng)?;
            cbits[cb as usize] = bit;
            state = st;
        } else {
            if ins.qubits != [0, 1, 2, 3] {
                return Err(bad(
                    "E_ARITY",
                    "MEASURE ALL covers qubits 0..3",
                    "write `MEASURE ALL` or `MEASURE q -> c`",
                ));
            }
            for q in 0..NUM_QUBITS {
                let (bit, st) = measure(&state, q as i64, &mut local_rng)?;
                cbits[q] = bit;
                state = st;
            }
        }
    } else if op == "RESET" {
        if ins.qubits.len() != 1 {
            return Err(bad("E_ARITY", "RESET takes 1 qubit", "write `RESET q`"));
        }
        state = reset(&state, ins.qubits[0], &mut local_rng)?;
    } else {
        // cond is validated first (spec); the gate is always validated,
        // even when the IF condition is false.
        if let Some(cond) = ins.cond {
            validate_cond(cond)?;
        }
        let new = apply_gate(&state, op, &ins.qubits, &ins.params)?;
        if let Some((c, v)) = ins.cond {
            if m.cbits[c as usize] as i64 != v {
                return Ok(());
            }
        }
        state = new;
    }
    m.state = state;
    m.cbits = cbits;
    *rng = local_rng;
    Ok(())
}

fn run_ins(m: &mut Machine, instrs: &[Instruction], rng: &mut PyRandom) -> Result<(), QSimError> {
    for ins in instrs {
        step(m, ins, rng)?;
    }
    Ok(())
}

/// E_SHOTS is checked first.
pub fn run(program: &Program, shots: i64, rng: PyRandom) -> Result<RunResult, QSimError> {
    if !(1..=100000).contains(&shots) {
        return Err(bad(
            "E_SHOTS",
            format!("shots must be an integer in 1..100000, got {}", shots),
            "choose 1 to 100000",
        ));
    }
    let shots = shots as usize;
    let mut rng = rng;
    let instrs = &program.instructions[..];
    let has_measure = instrs.iter().any(|i| i.op == "MEASURE");
    let dynamic = instrs
        .iter()
        .any(|i| i.op == "MEASURE" || i.op == "RESET" || i.cond.is_some());

    if !dynamic {
        let mut m = new_machine();
        run_ins(&mut m, instrs, &mut rng)?;
        let counts = sample(&m.state, shots, &mut rng);
        let probs = probabilities(&m.state);
        return Ok(RunResult { shots, counts, final_state: m.state, probabilities: probs, measured: false });
    }

    let mut k = 0;
    while k < instrs.len()
        && instrs[k].cond.is_none()
        && instrs[k].op != "MEASURE"
        && instrs[k].op != "RESET"
    {
        k += 1;
    }
    let mut base = new_machine();
    run_ins(&mut base, &instrs[..k], &mut rng)?;
    let rest = &instrs[k..];
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut final_state = base.state.clone();
    for _ in 0..shots {
        let mut m = Machine { state: base.state.clone(), cbits: [0; 4] };
        run_ins(&mut m, rest, &mut rng)?;
        let key = if has_measure {
            m.cbits.iter().rev().map(|b| b.to_string()).collect::<String>()
        } else {
            sample(&m.state, 1, &mut rng).into_iter().next().map(|(k, _)| k).unwrap_or_default()
        };
        *counts.entry(key).or_insert(0) += 1;
        final_state = m.state;
    }
    let probs = probabilities(&final_state);
    Ok(RunResult { shots, counts, final_state, probabilities: probs, measured: has_measure })
}
