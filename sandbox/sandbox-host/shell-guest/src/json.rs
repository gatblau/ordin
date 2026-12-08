//! A minimal JSON reader and string writer for the header line (SG-AS-8) and the broker
//! envelopes (SG-G4-3/4). The crate has no dependencies (SG-AS-2).

#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

impl Json {
    pub fn get(&self, k: &str) -> Option<&Json> {
        match self {
            Json::Obj(v) => v.iter().find(|(n, _)| n == k).map(|(_, j)| j),
            _ => None,
        }
    }
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Json::Str(s) => Some(s),
            _ => None,
        }
    }
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Json::Num(n) => Some(*n),
            _ => None,
        }
    }
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Json::Bool(b) => Some(*b),
            _ => None,
        }
    }
    pub fn as_arr(&self) -> Option<&[Json]> {
        match self {
            Json::Arr(v) => Some(v),
            _ => None,
        }
    }
}

pub fn parse(s: &str) -> Result<Json, String> {
    let c: Vec<char> = s.chars().collect();
    let mut i = 0;
    let v = value(&c, &mut i, 0)?;
    ws(&c, &mut i);
    if i != c.len() {
        return Err("trailing characters".into());
    }
    Ok(v)
}

fn ws(c: &[char], i: &mut usize) {
    while *i < c.len() && c[*i].is_whitespace() {
        *i += 1;
    }
}

fn value(c: &[char], i: &mut usize, depth: u32) -> Result<Json, String> {
    if depth > 64 {
        return Err("too deep".into());
    }
    ws(c, i);
    match c.get(*i) {
        Some('{') => {
            *i += 1;
            let mut v = Vec::new();
            ws(c, i);
            if c.get(*i) == Some(&'}') {
                *i += 1;
                return Ok(Json::Obj(v));
            }
            loop {
                ws(c, i);
                let k = match value(c, i, depth + 1)? {
                    Json::Str(s) => s,
                    _ => return Err("object key".into()),
                };
                ws(c, i);
                if c.get(*i) != Some(&':') {
                    return Err("expected :".into());
                }
                *i += 1;
                let val = value(c, i, depth + 1)?;
                v.push((k, val));
                ws(c, i);
                match c.get(*i) {
                    Some(',') => *i += 1,
                    Some('}') => {
                        *i += 1;
                        return Ok(Json::Obj(v));
                    }
                    _ => return Err("expected , or }".into()),
                }
            }
        }
        Some('[') => {
            *i += 1;
            let mut v = Vec::new();
            ws(c, i);
            if c.get(*i) == Some(&']') {
                *i += 1;
                return Ok(Json::Arr(v));
            }
            loop {
                v.push(value(c, i, depth + 1)?);
                ws(c, i);
                match c.get(*i) {
                    Some(',') => *i += 1,
                    Some(']') => {
                        *i += 1;
                        return Ok(Json::Arr(v));
                    }
                    _ => return Err("expected , or ]".into()),
                }
            }
        }
        Some('"') => {
            *i += 1;
            let mut s = String::new();
            loop {
                let ch = *c.get(*i).ok_or("unterminated string")?;
                *i += 1;
                match ch {
                    '"' => return Ok(Json::Str(s)),
                    '\\' => {
                        let e = *c.get(*i).ok_or("bad escape")?;
                        *i += 1;
                        match e {
                            'n' => s.push('\n'),
                            't' => s.push('\t'),
                            'r' => s.push('\r'),
                            'b' => s.push('\x08'),
                            'f' => s.push('\x0c'),
                            'u' => {
                                let hex: String =
                                    c.get(*i..*i + 4).ok_or("bad escape")?.iter().collect();
                                *i += 4;
                                let mut cp =
                                    u32::from_str_radix(&hex, 16).map_err(|_| "bad escape")?;
                                if (0xD800..0xDC00).contains(&cp)
                                    && c.get(*i) == Some(&'\\')
                                    && c.get(*i + 1) == Some(&'u')
                                {
                                    let hex2: String =
                                        c.get(*i + 2..*i + 6).ok_or("bad escape")?.iter().collect();
                                    if let Ok(lo) = u32::from_str_radix(&hex2, 16) {
                                        if (0xDC00..0xE000).contains(&lo) {
                                            cp = 0x10000 + ((cp - 0xD800) << 10) + (lo - 0xDC00);
                                            *i += 6;
                                        }
                                    }
                                }
                                s.push(char::from_u32(cp).unwrap_or('\u{fffd}'));
                            }
                            other => s.push(other),
                        }
                    }
                    other => s.push(other),
                }
            }
        }
        Some('t') if c[*i..].starts_with(&['t', 'r', 'u', 'e']) => {
            *i += 4;
            Ok(Json::Bool(true))
        }
        Some('f') if c[*i..].starts_with(&['f', 'a', 'l', 's', 'e']) => {
            *i += 5;
            Ok(Json::Bool(false))
        }
        Some('n') if c[*i..].starts_with(&['n', 'u', 'l', 'l']) => {
            *i += 4;
            Ok(Json::Null)
        }
        Some(ch) if *ch == '-' || ch.is_ascii_digit() => {
            let start = *i;
            while *i < c.len()
                && (c[*i].is_ascii_digit() || matches!(c[*i], '-' | '+' | '.' | 'e' | 'E'))
            {
                *i += 1;
            }
            let t: String = c[start..*i].iter().collect();
            t.parse().map(Json::Num).map_err(|_| "bad number".into())
        }
        _ => Err("unexpected character".into()),
    }
}

/// A JSON string literal for `s`.
pub fn quote(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('"');
    for ch in s.chars() {
        match ch {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}
