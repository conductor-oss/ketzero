//! Tokenizer (design/lang.md). ASCII only; columns are 1-based character indices.
use qsim4_core::{py_str_repr, QSimError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokKind { Int, Num, Word, Arrow, EqEq, Comma, LParen, RParen, Op }

#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    pub kind: TokKind,
    pub text: String,
    /// 1-based CHARACTER index.
    pub col: usize,
    pub space_before: bool,
}

fn digits(c: &[char], mut p: usize) -> usize {
    while p < c.len() && c[p].is_ascii_digit() {
        p += 1;
    }
    p
}

/// Length-end of a NUM match starting at `pos`, if any.
fn match_num(c: &[char], pos: usize) -> Option<usize> {
    let d = digits(c, pos);
    let mut end;
    if d > pos {
        end = d;
        if end < c.len() && c[end] == '.' {
            end = digits(c, end + 1);
        }
    } else if pos < c.len() && c[pos] == '.' {
        let e = digits(c, pos + 1);
        if e == pos + 1 {
            return None;
        }
        end = e;
    } else {
        return None;
    }
    if end < c.len() && (c[end] == 'e' || c[end] == 'E') {
        let mut p = end + 1;
        if p < c.len() && (c[p] == '+' || c[p] == '-') {
            p += 1;
        }
        let e = digits(c, p);
        if e > p {
            end = e;
        }
    }
    Some(end)
}

pub fn tokenize(code: &str, line: usize) -> Result<Vec<Token>, QSimError> {
    let c: Vec<char> = code.chars().collect();
    let n = c.len();
    let mut tokens = Vec::new();
    let mut pos = 0;
    let mut space = false;
    while pos < n {
        let ch = c[pos];
        let (kind, end): (Option<TokKind>, usize);
        if matches!(ch, ' ' | '\t' | '\r' | '\x0c' | '\x0b') {
            let mut p = pos;
            while p < n && matches!(c[p], ' ' | '\t' | '\r' | '\x0c' | '\x0b') {
                p += 1;
            }
            space = true;
            pos = p;
            continue;
        } else if let Some(e) = match_num(&c, pos) {
            let t: String = c[pos..e].iter().collect();
            kind = Some(if t.contains(|x| x == '.' || x == 'e' || x == 'E') { TokKind::Num } else { TokKind::Int });
            end = e;
        } else if ch.is_ascii_alphabetic() || ch == '_' {
            let mut p = pos + 1;
            while p < n && (c[p].is_ascii_alphanumeric() || c[p] == '_') {
                p += 1;
            }
            kind = Some(TokKind::Word);
            end = p;
        } else if ch == '-' && pos + 1 < n && c[pos + 1] == '>' {
            kind = Some(TokKind::Arrow);
            end = pos + 2;
        } else if ch == '=' && pos + 1 < n && c[pos + 1] == '=' {
            kind = Some(TokKind::EqEq);
            end = pos + 2;
        } else if ch == ',' {
            kind = Some(TokKind::Comma);
            end = pos + 1;
        } else if ch == '(' {
            kind = Some(TokKind::LParen);
            end = pos + 1;
        } else if ch == ')' {
            kind = Some(TokKind::RParen);
            end = pos + 1;
        } else if matches!(ch, '+' | '-' | '*' | '/') {
            kind = Some(TokKind::Op);
            end = pos + 1;
        } else {
            return Err(QSimError::new(
                "E_PARSE",
                format!("unexpected character {}", py_str_repr(&ch.to_string())),
                "use only letters, digits, spaces, commas, parentheses, `+ - * /`, `->`, `==` and `#` comments",
            )
            .at(line, pos + 1));
        }
        tokens.push(Token {
            kind: kind.unwrap(),
            text: c[pos..end].iter().collect(),
            col: pos + 1,
            space_before: space,
        });
        space = false;
        pos = end;
    }
    Ok(tokens)
}
