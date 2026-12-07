//! Python-compatible text formatting.

/// `repr(float)`: shortest round-trip, "1.0", "1e-05", "1e+16", "inf", "nan".
pub fn py_float_repr(x: f64) -> String {
    if x.is_nan() {
        return "nan".to_string();
    }
    if x.is_infinite() {
        return if x < 0.0 { "-inf" } else { "inf" }.to_string();
    }
    let sign = if x.is_sign_negative() { "-" } else { "" };
    if x == 0.0 {
        return format!("{}0.0", sign);
    }
    // Rust's `{:e}` yields the shortest round-trip digits: "d.ddde<exp>".
    let s = format!("{:e}", x.abs());
    let (mant, exp) = s.split_once('e').unwrap();
    let exp10: i32 = exp.parse().unwrap();
    let digits: String = mant.chars().filter(|c| *c != '.').collect();
    let n = digits.len() as i32;
    let decpt = exp10 + 1;
    let mut out = String::from(sign);
    if decpt <= -4 || decpt > 16 {
        out.push_str(&digits[..1]);
        if n > 1 {
            out.push('.');
            out.push_str(&digits[1..]);
        }
        out.push('e');
        out.push(if exp10 < 0 { '-' } else { '+' });
        out.push_str(&format!("{:02}", exp10.abs()));
    } else if decpt <= 0 {
        out.push_str("0.");
        for _ in 0..(-decpt) {
            out.push('0');
        }
        out.push_str(&digits);
    } else if decpt >= n {
        out.push_str(&digits);
        for _ in 0..(decpt - n) {
            out.push('0');
        }
        out.push_str(".0");
    } else {
        out.push_str(&digits[..decpt as usize]);
        out.push('.');
        out.push_str(&digits[decpt as usize..]);
    }
    out
}

/// `round(x, ndigits)`, correctly rounded.
pub fn py_round(x: f64, ndigits: i32) -> f64 {
    if !x.is_finite() || x == 0.0 {
        return x;
    }
    if ndigits > 323 {
        return x;
    }
    if ndigits < -308 {
        return 0.0 * x;
    }
    if ndigits >= 0 {
        let s = format!("{:.*}", ndigits as usize, x);
        return s.parse::<f64>().unwrap_or(x);
    }
    // negative ndigits: round the exact integer part half-to-even at 10^-ndigits.
    let k = (-ndigits) as usize;
    // Exact integer digits of the truncated value: truncation is exact, so no double rounding;
    // the discarded fraction is accounted for through `exact_frac` below.
    let s = format!("{:.0}", x.abs().trunc());
    let neg = x < 0.0;
    if s.len() <= k {
        // |x| < 10^k: result is 0 or 10^k (when |x| > 5*10^(k-1), or == with even rule -> 0)
        let ax = x.abs();
        let half: f64 = format!("5e{}", k - 1).parse().unwrap();
        let r = if ax > half { format!("1e{}", k).parse().unwrap() } else { 0.0 };
        return if neg { -r } else { r };
    }
    let (head, tail) = s.split_at(s.len() - k);
    let mut head_digits: Vec<u8> = head.bytes().collect();
    let first = tail.as_bytes()[0];
    let rest_nonzero = tail.as_bytes()[1..].iter().any(|b| *b != b'0');
    let last_odd = (head_digits[head_digits.len() - 1] - b'0') % 2 == 1;
    let exact_frac = x.abs().fract() != 0.0;
    let up = first > b'5'
        || (first == b'5' && (rest_nonzero || exact_frac || last_odd));
    if up {
        let mut i = head_digits.len();
        loop {
            if i == 0 {
                head_digits.insert(0, b'1');
                break;
            }
            i -= 1;
            if head_digits[i] == b'9' {
                head_digits[i] = b'0';
            } else {
                head_digits[i] += 1;
                break;
            }
        }
    }
    let text = format!("{}e{}", String::from_utf8(head_digits).unwrap(), k);
    let r: f64 = text.parse().unwrap_or(x);
    if neg {
        -r
    } else {
        r
    }
}

fn is_printable(c: char) -> bool {
    let u = c as u32;
    if u < 0x20 || u == 0x7f {
        return false;
    }
    if u < 0x7f {
        return true;
    }
    if (0x80..0xa0).contains(&u) {
        return false;
    }
    match u {
        0xa0 | 0xad | 0x1680 | 0x180e | 0x2000..=0x200f | 0x2028..=0x202f | 0x205f..=0x2064
        | 0x2066..=0x206f | 0x3000 | 0xfeff | 0xfff9..=0xfffb | 0x0600..=0x0605 | 0x061c
        | 0x06dd | 0x070f | 0xe0001 | 0xe0020..=0xe007f => return false,
        0xe000..=0xf8ff | 0xf0000..=0x10ffff | 0xfdd0..=0xfdef => return false,
        _ => {}
    }
    if u & 0xfffe == 0xfffe {
        return false;
    }
    true
}

fn push_escape(out: &mut String, c: char) {
    let u = c as u32;
    if u <= 0xff {
        out.push_str(&format!("\\x{:02x}", u));
    } else if u <= 0xffff {
        out.push_str(&format!("\\u{:04x}", u));
    } else {
        out.push_str(&format!("\\U{:08x}", u));
    }
}

fn repr_impl(s: &str, ascii_only: bool) -> String {
    let quote = if s.contains('\'') && !s.contains('"') { '"' } else { '\'' };
    let mut out = String::with_capacity(s.len() + 2);
    out.push(quote);
    for c in s.chars() {
        if c == quote || c == '\\' {
            out.push('\\');
            out.push(c);
        } else if c == '\t' {
            out.push_str("\\t");
        } else if c == '\n' {
            out.push_str("\\n");
        } else if c == '\r' {
            out.push_str("\\r");
        } else if !c.is_ascii() && ascii_only {
            push_escape(&mut out, c);
        } else if c == ' ' || is_printable(c) {
            out.push(c);
        } else {
            push_escape(&mut out, c);
        }
    }
    out.push(quote);
    out
}

/// `repr(str)`.
pub fn py_str_repr(s: &str) -> String {
    repr_impl(s, false)
}

/// `ascii(str)`.
pub fn py_ascii(s: &str) -> String {
    repr_impl(s, true)
}

/// `json.dumps(str)` with ensure_ascii.
pub fn json_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c if c.is_ascii() && (c as u32) != 0x7f => out.push(c),
            c => {
                let mut buf = [0u16; 2];
                for unit in c.encode_utf16(&mut buf) {
                    out.push_str(&format!("\\u{:04x}", unit));
                }
            }
        }
    }
    out.push('"');
    out
}

/// safe_repr of an int given as text: "<N-bit integer>" past 1000 bits.
pub fn py_int_text_repr(text: &str) -> String {
    let t = text.trim();
    let (neg, body) = match t.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, t.strip_prefix('+').unwrap_or(t)),
    };
    let digits: String = body.chars().filter(|c| c.is_ascii_digit()).collect();
    let trimmed = digits.trim_start_matches('0');
    if trimmed.is_empty() {
        return "0".to_string();
    }
    let words = crate::rng::decimal_to_words(trimmed);
    let top = *words.last().unwrap();
    let bits = (words.len() as u32 - 1) * 32 + (32 - top.leading_zeros());
    if bits > 1000 {
        return format!("<{}-bit integer>", bits);
    }
    if neg {
        format!("-{}", trimmed)
    } else {
        trimmed.to_string()
    }
}
