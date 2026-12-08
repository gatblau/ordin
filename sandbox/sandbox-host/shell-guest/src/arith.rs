//! Shell arithmetic (`$((…))`, `((…))`, `let`): 64-bit signed integers (SG-G1-1).

pub trait Env {
    fn get(&mut self, name: &str) -> String;
    fn set(&mut self, name: &str, v: i64);
}

#[derive(Debug, Clone)]
enum E {
    Num(i64),
    Var(String),
    Un(&'static str, Box<E>),
    Bin(&'static str, Box<E>, Box<E>),
    Assign(&'static str, String, Box<E>),
    IncDec {
        name: String,
        delta: i64,
        prefix: bool,
    },
    Cond(Box<E>, Box<E>, Box<E>),
    Comma(Box<E>, Box<E>),
}

struct P {
    t: Vec<char>,
    i: usize,
}

const BIN: &[(&str, u8)] = &[
    ("||", 1),
    ("&&", 2),
    ("|", 3),
    ("^", 4),
    ("&", 5),
    ("==", 6),
    ("!=", 6),
    ("<=", 7),
    (">=", 7),
    ("<", 7),
    (">", 7),
    ("<<", 8),
    (">>", 8),
    ("+", 9),
    ("-", 9),
    ("*", 10),
    ("/", 10),
    ("%", 10),
    ("**", 11),
];

const ASSIGN: &[&str] = &[
    "<<=", ">>=", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "=",
];

impl P {
    fn ws(&mut self) {
        while self.i < self.t.len() && self.t[self.i].is_whitespace() {
            self.i += 1;
        }
    }
    fn starts(&self, s: &str) -> bool {
        self.t[self.i..]
            .iter()
            .take(s.chars().count())
            .copied()
            .eq(s.chars())
    }
    fn comma(&mut self) -> Result<E, String> {
        let mut e = self.assign()?;
        loop {
            self.ws();
            if self.starts(",") {
                self.i += 1;
                let r = self.assign()?;
                e = E::Comma(Box::new(e), Box::new(r));
            } else {
                return Ok(e);
            }
        }
    }
    fn assign(&mut self) -> Result<E, String> {
        self.ws();
        let save = self.i;
        if let Some(name) = self.ident() {
            self.ws();
            for op in ASSIGN {
                if self.starts(op) && !(*op == "=" && self.starts("==")) {
                    self.i += op.len();
                    let r = self.assign()?;
                    return Ok(E::Assign(op, name, Box::new(r)));
                }
            }
        }
        self.i = save;
        self.cond()
    }
    fn cond(&mut self) -> Result<E, String> {
        let c = self.bin(1)?;
        self.ws();
        if self.starts("?") {
            self.i += 1;
            let a = self.assign()?;
            self.ws();
            if !self.starts(":") {
                return Err("expected `:`".into());
            }
            self.i += 1;
            let b = self.assign()?;
            return Ok(E::Cond(Box::new(c), Box::new(a), Box::new(b)));
        }
        Ok(c)
    }
    fn bin(&mut self, min: u8) -> Result<E, String> {
        let mut l = self.unary()?;
        loop {
            self.ws();
            let mut found = None;
            // Longest operator first.
            let mut ops: Vec<&(&str, u8)> = BIN.iter().collect();
            ops.sort_by_key(|(o, _)| std::cmp::Reverse(o.len()));
            // The longest operator at this point decides; a compound assignment (`+=` …)
            // or a lower-precedence operator ends this level.
            for (op, prec) in ops {
                if self.starts(op) {
                    let next = self.t.get(self.i + op.len()).copied();
                    if matches!(
                        *op,
                        "|" | "&" | "+" | "-" | "*" | "/" | "%" | "^" | "<<" | ">>"
                    ) && next == Some('=')
                    {
                        break;
                    }
                    if *prec >= min {
                        found = Some((*op, *prec));
                    }
                    break;
                }
            }
            let (op, prec) = match found {
                Some(f) => f,
                None => return Ok(l),
            };
            self.i += op.len();
            let r = if op == "**" {
                self.bin(prec)?
            } else {
                self.bin(prec + 1)?
            };
            l = E::Bin(op, Box::new(l), Box::new(r));
        }
    }
    fn unary(&mut self) -> Result<E, String> {
        self.ws();
        if self.starts("++") || self.starts("--") {
            let delta = if self.starts("++") { 1 } else { -1 };
            self.i += 2;
            self.ws();
            let name = self.ident().ok_or("expected a variable after ++/--")?;
            return Ok(E::IncDec {
                name,
                delta,
                prefix: true,
            });
        }
        for op in ["!", "~", "-", "+"] {
            if self.starts(op) {
                self.i += 1;
                let e = self.unary()?;
                return Ok(E::Un(op, Box::new(e)));
            }
        }
        self.primary()
    }
    fn primary(&mut self) -> Result<E, String> {
        self.ws();
        if self.starts("(") {
            self.i += 1;
            let e = self.comma()?;
            self.ws();
            if !self.starts(")") {
                return Err("expected `)`".into());
            }
            self.i += 1;
            return Ok(e);
        }
        if let Some(c) = self.t.get(self.i).copied() {
            if c.is_ascii_digit() {
                let mut s = String::new();
                while self.i < self.t.len()
                    && (self.t[self.i].is_ascii_alphanumeric() || self.t[self.i] == '#')
                {
                    s.push(self.t[self.i]);
                    self.i += 1;
                }
                return parse_num(&s).map(E::Num);
            }
        }
        if let Some(name) = self.ident() {
            self.ws();
            if self.starts("++") || self.starts("--") {
                let delta = if self.starts("++") { 1 } else { -1 };
                self.i += 2;
                return Ok(E::IncDec {
                    name,
                    delta,
                    prefix: false,
                });
            }
            return Ok(E::Var(name));
        }
        if self.i >= self.t.len() {
            return Err("expression expected".into());
        }
        Err(format!(
            "syntax error near `{}`",
            self.t[self.i..].iter().collect::<String>()
        ))
    }
    fn ident(&mut self) -> Option<String> {
        let c = *self.t.get(self.i)?;
        if !(c == '_' || c.is_ascii_alphabetic()) {
            return None;
        }
        let mut s = String::new();
        while self.i < self.t.len()
            && (self.t[self.i] == '_' || self.t[self.i].is_ascii_alphanumeric())
        {
            s.push(self.t[self.i]);
            self.i += 1;
        }
        Some(s)
    }
}

fn parse_num(s: &str) -> Result<i64, String> {
    let bad = || format!("invalid number `{s}`");
    if let Some((base, digits)) = s.split_once('#') {
        let b: u32 = base.parse().map_err(|_| bad())?;
        if !(2..=36).contains(&b) {
            return Err(bad());
        }
        return i64::from_str_radix(digits, b).map_err(|_| bad());
    }
    if let Some(h) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        return i64::from_str_radix(h, 16).map_err(|_| bad());
    }
    if s.len() > 1 && s.starts_with('0') {
        return i64::from_str_radix(&s[1..], 8).map_err(|_| bad());
    }
    s.parse().map_err(|_| bad())
}

fn var_value(env: &mut dyn Env, name: &str, depth: u32) -> Result<i64, String> {
    let v = env.get(name);
    let v = v.trim();
    if v.is_empty() {
        return Ok(0);
    }
    if let Ok(n) = parse_num(v) {
        return Ok(n);
    }
    if depth > 8 {
        return Err("expression recursion level exceeded".into());
    }
    // A variable holding an expression is evaluated (as bash does).
    eval_depth(v, env, depth + 1)
}

fn ev(e: &E, env: &mut dyn Env, depth: u32) -> Result<i64, String> {
    Ok(match e {
        E::Num(n) => *n,
        E::Var(n) => var_value(env, n, depth)?,
        E::Un(op, a) => {
            let v = ev(a, env, depth)?;
            match *op {
                "!" => (v == 0) as i64,
                "~" => !v,
                "-" => v.wrapping_neg(),
                _ => v,
            }
        }
        E::Bin(op, a, b) => {
            if *op == "&&" {
                return Ok((ev(a, env, depth)? != 0 && ev(b, env, depth)? != 0) as i64);
            }
            if *op == "||" {
                return Ok((ev(a, env, depth)? != 0 || ev(b, env, depth)? != 0) as i64);
            }
            let x = ev(a, env, depth)?;
            let y = ev(b, env, depth)?;
            binop(op, x, y)?
        }
        E::Assign(op, name, r) => {
            let rv = ev(r, env, depth)?;
            let v = if *op == "=" {
                rv
            } else {
                let cur = var_value(env, name, depth)?;
                binop(&op[..op.len() - 1], cur, rv)?
            };
            env.set(name, v);
            v
        }
        E::IncDec {
            name,
            delta,
            prefix,
        } => {
            let cur = var_value(env, name, depth)?;
            let new = cur.wrapping_add(*delta);
            env.set(name, new);
            if *prefix {
                new
            } else {
                cur
            }
        }
        E::Cond(c, a, b) => {
            if ev(c, env, depth)? != 0 {
                ev(a, env, depth)?
            } else {
                ev(b, env, depth)?
            }
        }
        E::Comma(a, b) => {
            ev(a, env, depth)?;
            ev(b, env, depth)?
        }
    })
}

fn binop(op: &str, x: i64, y: i64) -> Result<i64, String> {
    Ok(match op {
        "+" => x.wrapping_add(y),
        "-" => x.wrapping_sub(y),
        "*" => x.wrapping_mul(y),
        "/" | "%" => {
            if y == 0 {
                return Err("division by zero".into());
            }
            if op == "/" {
                x.wrapping_div(y)
            } else {
                x.wrapping_rem(y)
            }
        }
        "**" => {
            if y < 0 {
                return Err("exponent less than 0".into());
            }
            x.wrapping_pow(y.min(u32::MAX as i64) as u32)
        }
        "<<" => x.wrapping_shl(y as u32),
        ">>" => x.wrapping_shr(y as u32),
        "&" => x & y,
        "|" => x | y,
        "^" => x ^ y,
        "==" => (x == y) as i64,
        "!=" => (x != y) as i64,
        "<" => (x < y) as i64,
        "<=" => (x <= y) as i64,
        ">" => (x > y) as i64,
        ">=" => (x >= y) as i64,
        _ => return Err(format!("unknown operator {op}")),
    })
}

pub fn eval(src: &str, env: &mut dyn Env) -> Result<i64, String> {
    eval_depth(src, env, 0)
}

fn eval_depth(src: &str, env: &mut dyn Env, depth: u32) -> Result<i64, String> {
    let mut p = P {
        t: src.chars().collect(),
        i: 0,
    };
    p.ws();
    if p.i >= p.t.len() {
        return Ok(0);
    }
    let e = p.comma()?;
    p.ws();
    if p.i < p.t.len() {
        return Err(format!(
            "syntax error in expression (error token is \"{}\")",
            p.t[p.i..].iter().collect::<String>()
        ));
    }
    ev(&e, env, depth)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    struct M(HashMap<String, String>);
    impl Env for M {
        fn get(&mut self, n: &str) -> String {
            self.0.get(n).cloned().unwrap_or_default()
        }
        fn set(&mut self, n: &str, v: i64) {
            self.0.insert(n.into(), v.to_string());
        }
    }

    #[test]
    fn arithmetic() {
        let mut m = M(HashMap::new());
        assert_eq!(eval("1 + 2 * 3", &mut m), Ok(7));
        assert_eq!(eval("(1 + 2) * 3", &mut m), Ok(9));
        assert_eq!(eval("2 ** 10", &mut m), Ok(1024));
        assert_eq!(eval("x = 5, x += 2, x", &mut m), Ok(7));
        assert_eq!(eval("x++", &mut m), Ok(7));
        assert_eq!(eval("x", &mut m), Ok(8));
        assert_eq!(eval("x > 3 ? 1 : 0", &mut m), Ok(1));
        assert_eq!(eval("0x10 + 010", &mut m), Ok(24));
        assert_eq!(eval("1 / 0", &mut m), Err("division by zero".into()));
        assert_eq!(eval("-3 % 2", &mut m), Ok(-1));
        assert_eq!(eval("1 << 4 | 1", &mut m), Ok(17));
        assert_eq!(eval("!0 && 2 >= 2", &mut m), Ok(1));
    }
}
