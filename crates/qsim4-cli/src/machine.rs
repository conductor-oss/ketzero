//! JSON-lines machine protocol (`qsim4 machine`).
use crate::json::{self, Json};
use crate::format;
use qsim4_core::{apply_gate, probabilities, sample, PyRandom, QSimError, State, C64, DIM};
use qsim4_lang::{new_machine, parse, parse_line, run, step, Instruction, Machine};
use std::io::{BufRead, Write};

type R<T> = Result<T, String>;

fn int(v: Option<&Json>, what: &str) -> R<i64> {
    v.and_then(|j| j.as_i64()).ok_or_else(|| format!("'{}' must be an integer", what))
}
fn opt_int(v: Option<&Json>, default: i64, what: &str) -> R<i64> {
    match v {
        None => Ok(default),
        Some(j) => int(Some(j), what),
    }
}
fn text<'a>(v: Option<&'a Json>, what: &str) -> R<&'a str> {
    match v {
        Some(Json::Str(s)) => Ok(s),
        _ => Err(format!("'{}' must be a string", what)),
    }
}
fn arr<'a>(v: Option<&'a Json>, what: &str) -> R<&'a Vec<Json>> {
    match v {
        Some(Json::Arr(a)) => Ok(a),
        _ => Err(format!("'{}' must be an array", what)),
    }
}
fn num(j: &Json) -> R<f64> {
    match j {
        Json::Float(f) => Ok(*f),
        Json::Int(t) => Ok(t.parse::<f64>().unwrap_or(if t.starts_with('-') {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        })),
        _ => Err("expected a number".into()),
    }
}
fn param(j: &Json) -> R<f64> {
    match j {
        Json::Str(s) => match s.as_str() {
            "nan" => Ok(f64::NAN),
            "inf" => Ok(f64::INFINITY),
            "-inf" => Ok(f64::NEG_INFINITY),
            _ => Err("params strings must be \"nan\", \"inf\" or \"-inf\"".into()),
        },
        j => num(j).map_err(|_| "params must be numbers".to_string()),
    }
}
fn ints(v: Option<&Json>, what: &str) -> R<Vec<i64>> {
    arr(v, what)?.iter().map(|j| int(Some(j), what)).collect()
}
fn params(v: Option<&Json>) -> R<Vec<f64>> {
    match v {
        None => Ok(vec![]),
        Some(_) => arr(v, "params")?.iter().map(param).collect(),
    }
}
fn state_of(v: Option<&Json>) -> R<State> {
    let a = arr(v, "state")?;
    if a.len() != DIM {
        return Err("'state' must have 16 entries".into());
    }
    let mut s = [C64::ZERO; DIM];
    for (k, e) in a.iter().enumerate() {
        match e {
            Json::Arr(p) if p.len() == 2 => s[k] = C64::new(num(&p[0])?, num(&p[1])?),
            _ => return Err("'state' entries must be [re,im]".into()),
        }
    }
    Ok(s)
}
fn state_json(s: &State) -> Json {
    Json::Arr(s.iter().map(|c| Json::Arr(vec![Json::Float(c.re), Json::Float(c.im)])).collect())
}
/// Seed of a request: default 0; any-length JSON integer, absolute value (as `random.Random(n)`).
fn seed_rng(v: Option<&Json>) -> R<PyRandom> {
    match v {
        None => Ok(PyRandom::from_u64(0)),
        Some(Json::Int(t)) => {
            PyRandom::from_seed_text(t).ok_or_else(|| "'seed' must be an integer".to_string())
        }
        _ => Err("'seed' must be an integer".into()),
    }
}
fn obj(kv: Vec<(&str, Json)>) -> Json {
    Json::Obj(kv.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}
fn s(x: &str) -> Json {
    Json::Str(x.to_string())
}
fn ok_result(mut extra: Vec<(&str, Json)>) -> Json {
    let mut kv = vec![("ok", Json::Bool(true)), ("result", s("ok"))];
    kv.append(&mut extra);
    obj(kv)
}
fn err_result(e: &QSimError) -> Json {
    obj(vec![
        ("ok", Json::Bool(true)),
        ("result", s(&e.code)),
        ("error", s(&e.to_string())),
    ])
}

fn instruction(j: &Json) -> R<Instruction> {
    let op = text(j.get("op"), "ins.op")?.to_string();
    let qubits = ints(j.get("qubits"), "qubits")?;
    let params = params(j.get("params"))?;
    let cbit = match j.get("cbit") {
        None | Some(Json::Null) => None,
        Some(c) => Some(int(Some(c), "cbit")?),
    };
    let cond = match j.get("cond") {
        None | Some(Json::Null) => None,
        Some(Json::Arr(a)) if a.len() == 2 => {
            Some((int(Some(&a[0]), "cond")?, int(Some(&a[1]), "cond")?))
        }
        _ => return Err("'cond' must be [cbit,value] or null".into()),
    };
    let line = opt_int(j.get("line"), 0, "line")?.max(0) as usize;
    Ok(Instruction { op, qubits, params, cbit, cond, line })
}

fn handle(req: &Json, m: &mut Machine) -> R<Json> {
    let op = text(req.get("op"), "op")?;
    match op {
        "reset" => {
            *m = new_machine();
            Ok(obj(vec![("ok", Json::Bool(true))]))
        }
        "set" => {
            let st = state_of(req.get("state"))?;
            let cb = arr(req.get("cbits"), "cbits")?;
            if cb.len() != 4 {
                return Err("'cbits' must have 4 entries".into());
            }
            let mut cbits = [0u8; 4];
            for (i, c) in cb.iter().enumerate() {
                let v = int(Some(c), "cbits")?;
                if v != 0 && v != 1 {
                    return Err("'cbits' entries must be 0 or 1".into());
                }
                cbits[i] = v as u8;
            }
            *m = Machine { state: st, cbits };
            Ok(obj(vec![("ok", Json::Bool(true))]))
        }
        "step" => {
            let t = text(req.get("text"), "text")?;
            let mut r = seed_rng(req.get("seed"))?;
            match parse_line(t, 1) {
                Err(e) => Ok(err_result(&e)),
                Ok(None) => Ok(ok_result(vec![])),
                Ok(Some(ins)) => match step(m, &ins, &mut r) {
                    Ok(()) => Ok(ok_result(vec![])),
                    Err(e) => Ok(err_result(&e)),
                },
            }
        }
        "exec" => {
            let ins = instruction(req.get("ins").ok_or("'ins' is required")?)?;
            let mut r = seed_rng(req.get("seed"))?;
            match step(m, &ins, &mut r) {
                Ok(()) => Ok(ok_result(vec![])),
                Err(e) => Ok(err_result(&e)),
            }
        }
        "state" => Ok(obj(vec![
            ("ok", Json::Bool(true)),
            ("state", state_json(&m.state)),
            ("cbits", Json::Arr(m.cbits.iter().map(|c| Json::Int(c.to_string())).collect())),
            ("probs", Json::Arr(probabilities(&m.state).iter().map(|p| Json::Float(*p)).collect())),
        ])),
        "apply" => {
            let st = state_of(req.get("state"))?;
            let gate = text(req.get("gate"), "gate")?;
            let q = ints(req.get("qubits"), "qubits")?;
            let p = params(req.get("params"))?;
            match apply_gate(&st, gate, &q, &p) {
                Ok(ns) => Ok(ok_result(vec![("state", state_json(&ns))])),
                Err(e) => Ok(err_result(&e)),
            }
        }
        "run" => {
            let t = text(req.get("text"), "text")?;
            if let Some(Json::Int(t)) = req.get("shots") {
                if t.parse::<i64>().is_err() {
                    let e = QSimError::new(
                        "E_SHOTS",
                        &format!("shots must be an integer in 1..100000, got {}", t),
                        "choose 1 to 100000",
                    );
                    return Ok(err_result(&e));
                }
            }
            let shots = int(req.get("shots"), "shots")?;
            let r = match req.get("seed") {
                None | Some(Json::Null) => PyRandom::from_entropy(),
                sd => seed_rng(sd)?,
            };
            let res = parse(t, "<string>").and_then(|p| run(&p, shots, r));
            match res {
                Ok(rr) => Ok(ok_result(vec![("run", Json::Raw(format::render_json(&rr, false)))])),
                Err(e) => Ok(err_result(&e)),
            }
        }
        "sample" => {
            let st = state_of(req.get("state"))?;
            let shots = int(req.get("shots"), "shots")?;
            if shots < 0 {
                return Err("'shots' must be >= 0".into());
            }
            let mut r = seed_rng(req.get("seed"))?;
            let counts = sample(&st, shots as usize, &mut r);
            Ok(obj(vec![
                ("ok", Json::Bool(true)),
                (
                    "counts",
                    Json::Obj(counts.into_iter().map(|(k, v)| (k, Json::Int(v.to_string()))).collect()),
                ),
            ]))
        }
        other => Err(format!("unknown op '{}'", other)),
    }
}

pub fn run_machine(stdin: &mut dyn BufRead, stdout: &mut dyn Write) -> i32 {
    let mut m = new_machine();
    let mut buf: Vec<u8> = Vec::new();
    loop {
        buf.clear();
        match stdin.read_until(b'\n', &mut buf) {
            Ok(0) | Err(_) => return 0,
            Ok(_) => {}
        }
        let line = String::from_utf8_lossy(&buf);
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let reply = match json::parse(line) {
            Err(e) => fail(&e),
            Ok(req) => {
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| handle(&req, &mut m)));
                match r {
                    Ok(Ok(j)) => j,
                    Ok(Err(e)) => fail(&e),
                    Err(_) => fail("internal error"),
                }
            }
        };
        let mut out = json::to_string(&reply);
        out.push('\n');
        if stdout.write_all(out.as_bytes()).is_err() || stdout.flush().is_err() {
            return 0;
        }
    }
}

fn fail(e: &str) -> Json {
    obj(vec![("ok", Json::Bool(false)), ("error", s(e))])
}
