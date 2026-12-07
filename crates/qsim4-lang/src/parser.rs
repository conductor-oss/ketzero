//! Line and program parser: exact port of qsim4/lang/parser.py.
use crate::expr::evaluate;
use crate::lexer::{tokenize, TokKind, Token};
use crate::model::{Instruction, Program};
use qsim4_core::pyfmt::py_str_repr;
use qsim4_core::{GateSpec, QSimError, GATES};
use std::collections::HashSet;

const HUGE: i64 = 1_000_000_000;
const SAMPLE_PARAMS: [&str; 3] = ["pi/2", "0", "pi"];

fn is_operand_end(k: TokKind) -> bool {
    matches!(k, TokKind::Int | TokKind::Num | TokKind::Word | TokKind::RParen)
}

fn is_operand_start(k: TokKind) -> bool {
    matches!(k, TokKind::Int | TokKind::Num | TokKind::Word | TokKind::LParen)
}

fn is_statement(s: &str) -> bool {
    matches!(s, "MEASURE" | "RESET" | "BARRIER" | "IF")
}

fn is_sign(t: &Token) -> bool {
    t.kind == TokKind::Op && (t.text == "+" || t.text == "-")
}

fn to_int(text: &str) -> i64 {
    let t = text.trim_start_matches('0');
    let t = if t.is_empty() { "0" } else { t };
    if t.chars().count() > 18 {
        HUGE
    } else {
        t.parse::<i64>().unwrap_or(HUGE)
    }
}

fn show(v: i64, tok: &Token) -> String {
    if v.abs() >= HUGE {
        let n = tok.text.chars().count();
        let head: String = tok.text.chars().take(20).collect();
        if n > 20 {
            format!("{}...", head)
        } else {
            head
        }
    } else {
        v.to_string()
    }
}

struct Ctx {
    toks: Vec<Token>,
    line: usize,
    end_col: usize,
}

impl Ctx {
    fn err(&self, code: &str, msg: impl Into<String>, hint: impl Into<String>, tok: Option<&Token>) -> QSimError {
        let col = tok.map(|t| t.col).unwrap_or(self.end_col);
        QSimError::new(code, msg, hint).at(self.line, col)
    }

    /// Optionally signed integer at i -> (value, token, next_i).
    fn read_int(&self, i: usize) -> Option<(i64, Token, usize)> {
        if i >= self.toks.len() {
            return None;
        }
        let t = &self.toks[i];
        if t.kind == TokKind::Int {
            return Some((to_int(&t.text), t.clone(), i + 1));
        }
        if is_sign(t) && i + 1 < self.toks.len() && self.toks[i + 1].kind == TokKind::Int && !self.toks[i + 1].space_before {
            let v = to_int(&self.toks[i + 1].text);
            return Some((if t.text == "-" { -v } else { v }, t.clone(), i + 2));
        }
        None
    }

    fn qubit_range(&self, v: i64, tok: &Token) -> Result<(), QSimError> {
        if tok.kind == TokKind::Op || !(0..=3).contains(&v) {
            return Err(self.err(
                "E_QUBIT_RANGE",
                format!("qubit {} is out of range", show(v, tok)),
                "qubits are numbered 0 to 3",
                Some(tok),
            ));
        }
        Ok(())
    }

    fn cbit_range(&self, v: i64, tok: &Token) -> Result<(), QSimError> {
        if tok.kind == TokKind::Op || !(0..=3).contains(&v) {
            return Err(self.err(
                "E_CBIT_RANGE",
                format!("classical bit {} is out of range", show(v, tok)),
                "classical bits are numbered 0 to 3",
                Some(tok),
            ));
        }
        Ok(())
    }

    fn need_int(&self, i: usize, what: &str, hint: &str) -> Result<(i64, Token, usize), QSimError> {
        match self.read_int(i) {
            Some(r) => Ok(r),
            None => {
                let tok = self.toks.get(i);
                let found = match tok {
                    Some(t) => py_str_repr(&t.text),
                    None => "end of line".to_string(),
                };
                Err(self.err("E_PARSE", format!("expected {}, found {}", what, found), hint, tok))
            }
        }
    }
}

fn usage_example(spec: &GateSpec) -> String {
    let qs: Vec<String> = (0..spec.n_qubits).map(|i| i.to_string()).collect();
    let ps = SAMPLE_PARAMS[..spec.n_params.min(3)].join(" ");
    let mut example = format!("{} {}", spec.name, qs.join(" "));
    if !ps.is_empty() {
        example.push(' ');
        example.push_str(&ps);
    }
    example
}

fn usage(spec: &GateSpec) -> String {
    let nq = spec.n_qubits;
    let np = spec.n_params;
    let q = format!("{} qubit{}", nq, if nq == 1 { "" } else { "s" });
    let p = if np == 0 {
        "no parameters".to_string()
    } else {
        format!("{} parameter{}", np, if np == 1 { "" } else { "s" })
    };
    format!("{} takes {} and {}, e.g. `{}`", spec.name, q, p, usage_example(spec))
}

type Chunk = (Vec<Token>, usize);

fn split_params(c: &Ctx, rest: &[Token]) -> Result<Vec<Chunk>, QSimError> {
    let mut chunks: Vec<Chunk> = Vec::new();
    let mut cur: Vec<Token> = Vec::new();
    let mut depth: usize = 0;
    for (k, t) in rest.iter().enumerate() {
        if t.kind == TokKind::Comma && depth == 0 {
            chunks.push((std::mem::take(&mut cur), t.col));
            continue;
        }
        if let Some(prev) = cur.last() {
            let ends = is_operand_end(prev.kind);
            if ends && is_operand_start(t.kind) && !t.space_before {
                return Err(c.err(
                    "E_PARSE",
                    format!("{} and {} are glued together", py_str_repr(&prev.text), py_str_repr(&t.text)),
                    "write 2*pi, with an explicit `*`",
                    Some(t),
                ));
            }
            if depth == 0 && t.space_before && ends {
                let mut starts = is_operand_start(t.kind);
                if is_sign(t) {
                    let nxt = rest.get(k + 1);
                    starts = nxt.map(|n| !n.space_before).unwrap_or(false);
                }
                if starts {
                    chunks.push((std::mem::take(&mut cur), t.col));
                }
            }
        }
        if t.kind == TokKind::LParen {
            depth += 1;
        } else if t.kind == TokKind::RParen {
            depth = depth.saturating_sub(1);
        }
        cur.push(t.clone());
    }
    if !cur.is_empty() || !chunks.is_empty() {
        chunks.push((cur, c.end_col));
    }
    Ok(chunks)
}

// ---- difflib.get_close_matches(word, names, n=1, cutoff=0.6) ----

fn find_longest_match(
    a: &[char],
    b: &[char],
    b2j: &std::collections::HashMap<char, Vec<usize>>,
    alo: usize,
    ahi: usize,
    blo: usize,
    bhi: usize,
) -> (usize, usize, usize) {
    let (mut besti, mut bestj, mut bestsize) = (alo, blo, 0usize);
    let mut j2len: std::collections::HashMap<usize, usize> = std::collections::HashMap::new();
    for i in alo..ahi {
        let mut newj2len: std::collections::HashMap<usize, usize> = std::collections::HashMap::new();
        if let Some(js) = b2j.get(&a[i]) {
            for &j in js {
                if j < blo {
                    continue;
                }
                if j >= bhi {
                    break;
                }
                let prev = if j > 0 { j2len.get(&(j - 1)).copied().unwrap_or(0) } else { 0 };
                let k = prev + 1;
                newj2len.insert(j, k);
                if k > bestsize {
                    besti = i + 1 - k;
                    bestj = j + 1 - k;
                    bestsize = k;
                }
            }
        }
        j2len = newj2len;
    }
    while besti > alo && bestj > blo && a[besti - 1] == b[bestj - 1] {
        besti -= 1;
        bestj -= 1;
        bestsize += 1;
    }
    while besti + bestsize < ahi && bestj + bestsize < bhi && a[besti + bestsize] == b[bestj + bestsize] {
        bestsize += 1;
    }
    (besti, bestj, bestsize)
}

fn calc_ratio(matches: usize, length: usize) -> f64 {
    if length > 0 {
        2.0 * matches as f64 / length as f64
    } else {
        1.0
    }
}

/// Returns the candidate (if any) closest to `word`, as get_close_matches(...)[0].
fn close_match(word: &str, possibilities: &[&'static str]) -> Option<&'static str> {
    let cutoff = 0.6;
    let b: Vec<char> = word.chars().collect();
    let mut b2j: std::collections::HashMap<char, Vec<usize>> = std::collections::HashMap::new();
    for (j, ch) in b.iter().enumerate() {
        b2j.entry(*ch).or_default().push(j);
    }
    let mut fullbcount: std::collections::HashMap<char, isize> = std::collections::HashMap::new();
    for ch in &b {
        *fullbcount.entry(*ch).or_insert(0) += 1;
    }
    let mut best: Option<(f64, &'static str)> = None;
    for &x in possibilities {
        let a: Vec<char> = x.chars().collect();
        let (la, lb) = (a.len(), b.len());
        // real_quick_ratio
        if calc_ratio(la.min(lb), la + lb) < cutoff {
            continue;
        }
        // quick_ratio
        let mut avail: std::collections::HashMap<char, isize> = std::collections::HashMap::new();
        let mut matches = 0usize;
        for ch in &a {
            let numb = avail.get(ch).copied().unwrap_or_else(|| fullbcount.get(ch).copied().unwrap_or(0));
            avail.insert(*ch, numb - 1);
            if numb > 0 {
                matches += 1;
            }
        }
        if calc_ratio(matches, la + lb) < cutoff {
            continue;
        }
        // ratio
        let mut total = 0usize;
        let mut queue = vec![(0usize, la, 0usize, lb)];
        while let Some((alo, ahi, blo, bhi)) = queue.pop() {
            let (i, j, k) = find_longest_match(&a, &b, &b2j, alo, ahi, blo, bhi);
            if k > 0 {
                total += k;
                if alo < i && blo < j {
                    queue.push((alo, i, blo, j));
                }
                if i + k < ahi && j + k < bhi {
                    queue.push((i + k, ahi, j + k, bhi));
                }
            }
        }
        let score = calc_ratio(total, la + lb);
        if score < cutoff {
            continue;
        }
        // heapq.nlargest(1, ...) on (score, candidate)
        let better = match best {
            None => true,
            Some((bs, bx)) => score > bs || (score == bs && x > bx),
        };
        if better {
            best = Some((score, x));
        }
    }
    best.map(|(_, x)| x)
}

fn parse_gate(c: &Ctx, mut i: usize, cond: Option<(i64, i64)>, line: usize) -> Result<Instruction, QSimError> {
    let word = &c.toks[i];
    let name = word.text.to_uppercase();
    let spec = match qsim4_core::gate_spec(&name) {
        Some(s) => s,
        None => {
            let names: Vec<&'static str> = GATES.iter().map(|g| g.name).collect();
            let hint = match close_match(&name, &names) {
                Some(m) => format!("did you mean {}? ", m),
                None => String::new(),
            };
            return Err(c.err(
                "E_UNKNOWN_GATE",
                format!("unknown gate {}", py_str_repr(&word.text)),
                format!("{}available gates: {}", hint, names.join(" ")),
                Some(word),
            ));
        }
    };
    i += 1;
    let mut qs: Vec<(i64, Token)> = Vec::new();
    for k in 0..spec.n_qubits {
        if k > 0 && i < c.toks.len() && c.toks[i].kind == TokKind::Comma {
            i += 1;
        }
        if i >= c.toks.len() {
            return Err(c.err(
                "E_ARITY",
                format!("{} needs {} qubit operand(s), found {}", name, spec.n_qubits, k),
                usage(spec),
                None,
            ));
        }
        match c.read_int(i) {
            None => {
                let t = &c.toks[i];
                return Err(c.err(
                    "E_PARSE",
                    format!("expected a qubit number, found {}", py_str_repr(&t.text)),
                    format!("qubits are integers 0 to 3, `{}`", usage_example(spec)),
                    Some(t),
                ));
            }
            Some((v, t, ni)) => {
                qs.push((v, t));
                i = ni;
            }
        }
    }
    // syntax first: a trailing comma, or a parameter glued to the last qubit
    if i < c.toks.len() && c.toks[i].kind == TokKind::Comma {
        if i + 1 >= c.toks.len() {
            return Err(c.err("E_PARSE", "unexpected ',' at end of line", "remove the trailing comma", Some(&c.toks[i])));
        }
        i += 1;
    } else if spec.n_params > 0 && i < c.toks.len() && !c.toks[i].space_before {
        let prev = &c.toks[i - 1];
        return Err(c.err(
            "E_PARSE",
            format!("{} and {} are glued together", py_str_repr(&prev.text), py_str_repr(&c.toks[i].text)),
            "separate the qubit from the parameter with a space or comma",
            Some(&c.toks[i]),
        ));
    }
    let rest = &c.toks[i..];
    let chunks: Vec<Chunk>;
    if spec.n_params == 0 {
        if !rest.is_empty() {
            let mut n_int = 0usize;
            let mut j = 0usize;
            while j < rest.len() {
                if rest[j].kind == TokKind::Comma && j + 1 < rest.len() {
                    j += 1;
                }
                match c.read_int(i + j) {
                    None => break,
                    Some((_, _, ni)) => {
                        n_int += 1;
                        j = ni - i;
                    }
                }
            }
            let found = if n_int > 0 && j >= rest.len() {
                format!("{} qubit operand(s)", spec.n_qubits + n_int)
            } else {
                "extra operands".to_string()
            };
            return Err(c.err(
                "E_ARITY",
                format!("{} needs {} qubit operand(s), found {}", name, spec.n_qubits, found),
                usage(spec),
                Some(&rest[0]),
            ));
        }
        chunks = Vec::new();
    } else {
        chunks = split_params(c, rest)?;
        if chunks.len() != spec.n_params {
            let mut tok: Option<&Token> = None;
            if chunks.len() > spec.n_params {
                tok = chunks[spec.n_params].0.first();
            }
            return Err(c.err(
                "E_ARITY",
                format!("{} got {} parameter(s), expected {}", name, chunks.len(), spec.n_params),
                usage(spec),
                tok,
            ));
        }
    }
    for (v, t) in &qs {
        c.qubit_range(*v, t)?;
    }
    let mut seen: HashSet<i64> = HashSet::new();
    for (v, t) in &qs {
        if !seen.insert(*v) {
            return Err(c.err(
                "E_DUP_QUBIT",
                format!("qubit {} is used twice in one gate", v),
                "use a different qubit for each operand",
                Some(t),
            ));
        }
    }
    let mut params = Vec::with_capacity(chunks.len());
    for (toks, end) in &chunks {
        params.push(evaluate(toks, c.line, *end)?);
    }
    Ok(Instruction {
        op: name,
        qubits: qs.iter().map(|(v, _)| *v).collect(),
        params,
        cbit: None,
        cond,
        line,
    })
}

fn parse_measure(c: &Ctx, line: usize) -> Result<Instruction, QSimError> {
    let usage = "write `MEASURE 0 -> 0` or `MEASURE ALL`";
    if c.toks.len() >= 2 && c.toks[1].kind == TokKind::Word && c.toks[1].text.to_uppercase() == "ALL" {
        if c.toks.len() > 2 {
            return Err(c.err(
                "E_PARSE",
                format!("unexpected {} after MEASURE ALL", py_str_repr(&c.toks[2].text)),
                usage,
                Some(&c.toks[2]),
            ));
        }
        return Ok(Instruction {
            op: "MEASURE".into(),
            qubits: vec![0, 1, 2, 3],
            params: vec![],
            cbit: None,
            cond: None,
            line,
        });
    }
    let (q, qt, i) = c.need_int(1, "a qubit number or ALL", usage)?;
    if i >= c.toks.len() || c.toks[i].kind != TokKind::Arrow {
        return Err(c.err("E_PARSE", "expected '->' after the qubit", usage, c.toks.get(i)));
    }
    let (cb, ct, i) = c.need_int(i + 1, "a classical bit number", usage)?;
    if i < c.toks.len() {
        return Err(c.err(
            "E_PARSE",
            format!("unexpected {} after the classical bit", py_str_repr(&c.toks[i].text)),
            usage,
            Some(&c.toks[i]),
        ));
    }
    c.cbit_range(cb, &ct)?;
    c.qubit_range(q, &qt)?;
    Ok(Instruction {
        op: "MEASURE".into(),
        qubits: vec![q],
        params: vec![],
        cbit: Some(cb),
        cond: None,
        line,
    })
}

fn parse_reset(c: &Ctx, line: usize) -> Result<Instruction, QSimError> {
    let usage = "RESET takes 1 qubit, e.g. `RESET 0`";
    if c.toks.len() < 2 {
        return Err(c.err("E_ARITY", "RESET needs 1 qubit operand, found 0", usage, None));
    }
    let (q, qt, i) = c.need_int(1, "a qubit number", usage)?;
    if i < c.toks.len() {
        return Err(c.err(
            "E_PARSE",
            format!("unexpected {} after the qubit", py_str_repr(&c.toks[i].text)),
            usage,
            Some(&c.toks[i]),
        ));
    }
    c.qubit_range(q, &qt)?;
    Ok(Instruction {
        op: "RESET".into(),
        qubits: vec![q],
        params: vec![],
        cbit: None,
        cond: None,
        line,
    })
}

fn parse_if(c: &Ctx, line: usize) -> Result<Instruction, QSimError> {
    let usage = "write `IF 0 == 1 X 2`";
    let (cb, ct, i) = c.need_int(1, "a classical bit number", usage)?;
    c.cbit_range(cb, &ct)?;
    if i >= c.toks.len() || c.toks[i].kind != TokKind::EqEq {
        return Err(c.err("E_PARSE", "expected '==' after the classical bit", usage, c.toks.get(i)));
    }
    let (v, vt, i) = c.need_int(i + 1, "0 or 1", "v is 0 or 1")?;
    if vt.kind == TokKind::Op || !(v == 0 || v == 1) {
        return Err(c.err(
            "E_PARSE",
            format!("condition value {} is not 0 or 1", show(v, &vt)),
            "v is 0 or 1",
            Some(&vt),
        ));
    }
    if i >= c.toks.len() {
        return Err(c.err("E_PARSE", "IF needs a gate after the condition", usage, None));
    }
    let g = &c.toks[i];
    if g.kind != TokKind::Word {
        return Err(c.err(
            "E_PARSE",
            format!("expected a gate name, found {}", py_str_repr(&g.text)),
            usage,
            Some(g),
        ));
    }
    let up = g.text.to_uppercase();
    if is_statement(&up) {
        return Err(c.err(
            "E_PARSE",
            format!("IF cannot guard {}", up),
            "IF only guards a gate, e.g. `IF 0 == 1 X 2`",
            Some(g),
        ));
    }
    parse_gate(c, i, Some((cb, v)), line)
}

/// Python `str.isspace` for one character.
fn py_space(ch: char) -> bool {
    matches!(
        ch,
        '\t' | '\n' | '\u{0b}' | '\u{0c}' | '\r' | '\u{1c}' | '\u{1d}' | '\u{1e}' | '\u{1f}' | ' ' | '\u{85}'
            | '\u{a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}'
            | '\u{205f}' | '\u{3000}'
    )
}

pub fn parse_line(text: &str, line: usize) -> Result<Option<Instruction>, QSimError> {
    let code = match text.find('#') {
        Some(p) => &text[..p],
        None => text,
    };
    let tokens = tokenize(code, line)?;
    if tokens.is_empty() {
        return Ok(None);
    }
    let end_col = code.trim_end_matches(py_space).chars().count() + 1;
    let c = Ctx { toks: tokens, line, end_col };
    let first = &c.toks[0];
    if first.kind != TokKind::Word {
        return Err(c.err(
            "E_PARSE",
            format!(
                "a statement must start with a gate or keyword, found {}",
                py_str_repr(&first.text)
            ),
            "start the line with a gate such as `H 0`, or MEASURE, RESET, BARRIER, IF",
            Some(first),
        ));
    }
    let kw = first.text.to_uppercase();
    match kw.as_str() {
        "MEASURE" => parse_measure(&c, line).map(Some),
        "RESET" => parse_reset(&c, line).map(Some),
        "BARRIER" => {
            if c.toks.len() > 1 {
                return Err(c.err("E_PARSE", "BARRIER takes no operands", "write just `BARRIER`", Some(&c.toks[1])));
            }
            Ok(Some(Instruction {
                op: "BARRIER".into(),
                qubits: vec![],
                params: vec![],
                cbit: None,
                cond: None,
                line,
            }))
        }
        "IF" => parse_if(&c, line).map(Some),
        _ => parse_gate(&c, 0, None, line).map(Some),
    }
}

/// Split exactly like Python `str.splitlines()`.
fn splitlines(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let bytes = text.as_bytes();
    let mut start = 0usize;
    let mut iter = text.char_indices().peekable();
    while let Some((idx, ch)) = iter.next() {
        let is_break = matches!(
            ch,
            '\n' | '\r' | '\u{0b}' | '\u{0c}' | '\u{1c}' | '\u{1d}' | '\u{1e}' | '\u{85}' | '\u{2028}' | '\u{2029}'
        );
        if !is_break {
            continue;
        }
        out.push(&text[start..idx]);
        let mut end = idx + ch.len_utf8();
        if ch == '\r' && end < bytes.len() && bytes[end] == b'\n' {
            iter.next();
            end += 1;
        }
        start = end;
    }
    if start < text.len() {
        out.push(&text[start..]);
    }
    out
}

/// Lines split exactly like Python `str.splitlines()`; raises the first error.
pub fn parse(text: &str, source: &str) -> Result<Program, QSimError> {
    let mut out = Vec::new();
    for (n, raw) in splitlines(text).into_iter().enumerate() {
        if let Some(ins) = parse_line(raw, n + 1)? {
            out.push(ins);
        }
    }
    Ok(Program { instructions: out, source: source.to_string() })
}
