//! Parameter expression evaluator (no eval). Port of qsim4/lang/expr.py.
use crate::lexer::{TokKind, Token};
use qsim4_core::{py_str_repr, QSimError};

const MAX_DEPTH: usize = 50;

struct P<'a> {
    t: &'a [Token],
    i: usize,
    line: usize,
    end_col: usize,
    depth: usize,
}

type R = Result<f64, QSimError>;

impl<'a> P<'a> {
    fn err(&self, msg: impl Into<String>, hint: &str, tok: Option<&Token>) -> QSimError {
        let col = tok.map(|t| t.col).unwrap_or(self.end_col);
        QSimError::new("E_PARAM", msg, hint).at(self.line, col)
    }
    fn peek(&self) -> Option<&'a Token> {
        self.t.get(self.i)
    }
    fn is_op(&self, set: &str) -> Option<&'a Token> {
        match self.peek() {
            Some(t) if t.kind == TokKind::Op && set.contains(t.text.as_str()) => Some(t),
            _ => None,
        }
    }
    fn enter(&mut self, tok: Option<&Token>) -> Result<(), QSimError> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(self.err(
                "expression is nested too deeply",
                &format!("keep nesting under {} levels", MAX_DEPTH),
                tok,
            ));
        }
        Ok(())
    }
    fn check(&self, v: f64, tok: Option<&Token>) -> R {
        if !v.is_finite() {
            return Err(self.err(
                "expression is not a finite number",
                "use values that stay finite, e.g. `pi/4`",
                tok,
            ));
        }
        Ok(v)
    }
    fn expr(&mut self) -> R {
        let mut v = self.term()?;
        while let Some(tok) = self.is_op("+-") {
            self.i += 1;
            let r = self.term()?;
            v = self.check(if tok.text == "+" { v + r } else { v - r }, Some(tok))?;
        }
        Ok(v)
    }
    fn term(&mut self) -> R {
        let mut v = self.unary()?;
        while let Some(tok) = self.is_op("*/") {
            self.i += 1;
            let r = self.unary()?;
            if tok.text == "*" {
                v = self.check(v * r, Some(tok))?;
            } else {
                if r == 0.0 {
                    return Err(self.err("division by zero", "divide by a non-zero value", Some(tok)));
                }
                v = self.check(v / r, Some(tok))?;
            }
        }
        Ok(v)
    }
    fn unary(&mut self) -> R {
        if let Some(tok) = self.is_op("+-") {
            self.i += 1;
            self.enter(Some(tok))?;
            let v = self.unary()?;
            self.depth -= 1;
            return Ok(if tok.text == "-" { -v } else { v });
        }
        self.atom()
    }
    fn atom(&mut self) -> R {
        let tok = match self.peek() {
            None => {
                return Err(self.err(
                    "expression ends unexpectedly",
                    "add a number, `pi`, or `(...)`",
                    None,
                ))
            }
            Some(t) => t,
        };
        match tok.kind {
            TokKind::Num | TokKind::Int => {
                self.i += 1;
                let v: f64 = tok.text.parse().unwrap_or(f64::INFINITY);
                self.check(v, Some(tok))
            }
            TokKind::Word => {
                if tok.text.eq_ignore_ascii_case("pi") {
                    self.i += 1;
                    return Ok(std::f64::consts::PI);
                }
                Err(self.err(
                    format!("unknown identifier {}", py_str_repr(&tok.text)),
                    "only `pi` is defined",
                    Some(tok),
                ))
            }
            TokKind::LParen => {
                self.i += 1;
                self.enter(Some(tok))?;
                let v = self.expr()?;
                self.depth -= 1;
                match self.peek() {
                    Some(c) if c.kind == TokKind::RParen => {
                        self.i += 1;
                        Ok(v)
                    }
                    other => Err(self.err(
                        "unbalanced parenthesis",
                        "add the missing `)`",
                        Some(other.unwrap_or(tok)),
                    )),
                }
            }
            _ => Err(self.err(
                format!("unexpected {} in expression", py_str_repr(&tok.text)),
                "write a number, `pi`, or `(...)`",
                Some(tok),
            )),
        }
    }
}

pub fn evaluate(tokens: &[Token], line: usize, end_col: usize) -> Result<f64, QSimError> {
    let mut p = P { t: tokens, i: 0, line, end_col, depth: 0 };
    if tokens.is_empty() {
        return Err(p.err("empty expression", "write a number or expression such as `pi/2`", None));
    }
    let v = p.expr()?;
    if let Some(extra) = p.peek() {
        return Err(p.err(
            format!("unexpected {} in expression", py_str_repr(&extra.text)),
            "separate parameters with a comma or fix the operator",
            Some(extra),
        ));
    }
    p.check(v, None)
}
