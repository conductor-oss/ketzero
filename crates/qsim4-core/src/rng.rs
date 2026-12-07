//! CPython-compatible Mersenne Twister (`random.Random`).

const N: usize = 624;
const M: usize = 397;

#[derive(Clone)]
pub struct PyRandom {
    mt: [u32; N],
    idx: usize,
}

fn init_genrand(s: u32) -> [u32; N] {
    let mut mt = [0u32; N];
    mt[0] = s;
    for i in 1..N {
        mt[i] = 1812433253u32
            .wrapping_mul(mt[i - 1] ^ (mt[i - 1] >> 30))
            .wrapping_add(i as u32);
    }
    mt
}

/// Characters Python's `int()` strips around its argument.
fn is_int_space(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\x0b' | '\x0c' | '\r' | ' ' | '\u{85}' | '\u{a0}' | '\u{1680}'
            | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}'
    )
}

impl PyRandom {
    pub fn from_u64(seed: u64) -> Self {
        let lo = seed as u32;
        let hi = (seed >> 32) as u32;
        if hi == 0 {
            Self::from_words(&[lo])
        } else {
            Self::from_words(&[lo, hi])
        }
    }

    /// `init_by_array` over the given little-endian 32-bit words.
    pub fn from_words(key: &[u32]) -> Self {
        let zero = [0u32];
        let key: &[u32] = if key.is_empty() { &zero } else { key };
        let mut mt = init_genrand(19650218);
        let mut i = 1usize;
        let mut j = 0usize;
        let klen = key.len();
        let mut k = if N > klen { N } else { klen };
        while k > 0 {
            mt[i] = (mt[i] ^ (mt[i - 1] ^ (mt[i - 1] >> 30)).wrapping_mul(1664525))
                .wrapping_add(key[j])
                .wrapping_add(j as u32);
            i += 1;
            j += 1;
            if i >= N {
                mt[0] = mt[N - 1];
                i = 1;
            }
            if j >= klen {
                j = 0;
            }
            k -= 1;
        }
        k = N - 1;
        while k > 0 {
            mt[i] = (mt[i] ^ (mt[i - 1] ^ (mt[i - 1] >> 30)).wrapping_mul(1566083941))
                .wrapping_sub(i as u32);
            i += 1;
            if i >= N {
                mt[0] = mt[N - 1];
                i = 1;
            }
            k -= 1;
        }
        mt[0] = 0x8000_0000;
        PyRandom { mt, idx: N }
    }

    /// Python `int()` syntax, absolute value, any length; `None` = not an int.
    pub fn from_seed_text(text: &str) -> Option<Self> {
        let t = text.trim_matches(is_int_space);
        let body = t.strip_prefix(|c| c == '+' || c == '-').unwrap_or(t);
        if body.is_empty() {
            return None;
        }
        let mut digits = String::with_capacity(body.len());
        let mut prev_us = true; // an underscore may not lead
        for c in body.chars() {
            if c == '_' {
                if prev_us {
                    return None;
                }
                prev_us = true;
            } else if c.is_ascii_digit() {
                digits.push(c);
                prev_us = false;
            } else {
                return None;
            }
        }
        if prev_us {
            return None;
        }
        Some(Self::from_words(&decimal_to_words(&digits)))
    }

    pub fn from_entropy() -> Self {
        use std::io::Read;
        let mut buf = [0u8; 64];
        let ok = std::fs::File::open("/dev/urandom")
            .and_then(|mut f| f.read_exact(&mut buf))
            .is_ok();
        if !ok {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let pid = std::process::id() as u128;
            let mut x = now ^ (pid << 64) ^ 0x9e37_79b9_7f4a_7c15;
            for b in buf.iter_mut() {
                x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                *b = (x >> 59) as u8 ^ (x >> 17) as u8;
            }
        }
        let words: Vec<u32> = buf
            .chunks(4)
            .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
            .collect();
        Self::from_words(&words)
    }

    fn twist(&mut self) {
        let mag = |y: u32| if y & 1 == 1 { 0x9908_b0dfu32 } else { 0 };
        for kk in 0..N {
            let y = (self.mt[kk] & 0x8000_0000) | (self.mt[(kk + 1) % N] & 0x7fff_ffff);
            self.mt[kk] = self.mt[(kk + M) % N] ^ (y >> 1) ^ mag(y);
        }
        self.idx = 0;
    }

    fn next_u32(&mut self) -> u32 {
        if self.idx >= N {
            self.twist();
        }
        let mut y = self.mt[self.idx];
        self.idx += 1;
        y ^= y >> 11;
        y ^= (y << 7) & 0x9d2c_5680;
        y ^= (y << 15) & 0xefc6_0000;
        y ^= y >> 18;
        y
    }

    pub fn random(&mut self) -> f64 {
        let a = (self.next_u32() >> 5) as f64;
        let b = (self.next_u32() >> 6) as f64;
        (a * 67108864.0 + b) * (1.0 / 9007199254740992.0)
    }
}

/// Little-endian u32 words of a non-negative decimal string (`[0]` for zero / empty).
pub fn decimal_to_words(digits: &str) -> Vec<u32> {
    let bytes: Vec<u8> = digits.bytes().filter(|b| b.is_ascii_digit()).collect();
    let mut words: Vec<u32> = Vec::new();
    let mut pos = 0;
    while pos < bytes.len() {
        let end = (pos + 9).min(bytes.len());
        let mut chunk = 0u64;
        for &b in &bytes[pos..end] {
            chunk = chunk * 10 + (b - b'0') as u64;
        }
        let mul = 10u64.pow((end - pos) as u32);
        let mut carry = chunk;
        for w in words.iter_mut() {
            let v = (*w as u64) * mul + carry;
            *w = v as u32;
            carry = v >> 32;
        }
        if carry > 0 {
            words.push(carry as u32);
        }
        pos = end;
    }
    if words.is_empty() {
        words.push(0);
    }
    words
}
