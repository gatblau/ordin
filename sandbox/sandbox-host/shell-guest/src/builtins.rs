//! Builtins: commands that change or read the interpreter's own state (SG-G1-1).

use crate::exec::{io_reason, Flow, Io, Shell, X};
use crate::parse::is_name;

pub type Builtin = fn(&mut Shell, &[String], &Io) -> X;

pub fn lookup(name: &str) -> Option<Builtin> {
    Some(match name {
        ":" | "true" => |_, _, _| Ok(0),
        "false" => |_, _, _| Ok(1),
        "echo" => echo,
        "printf" => printf,
        "cd" => cd,
        "pwd" => |sh, _, io| {
            io.print(&format!("{}\n", sh.cwd));
            Ok(0)
        },
        "export" => export,
        "readonly" => readonly,
        "unset" => unset,
        "set" => set,
        "shift" => shift,
        "read" => read,
        "test" => test,
        "[" => bracket,
        "local" => local,
        "declare" | "typeset" => declare,
        "return" => ret,
        "exit" => exit,
        "break" => |sh, a, io| loop_ctl(sh, a, io, true),
        "continue" => |sh, a, io| loop_ctl(sh, a, io, false),
        "eval" => |sh, a, _| sh.eval_source(&a[1..].join(" ")),
        "source" | "." => source,
        "type" => type_,
        "command" => command,
        "let" => let_,
        "exec" | "trap" | "wait" | "jobs" | "fg" | "bg" | "disown" | "kill" | "suspend"
        | "ulimit" | "umask" | "times" | "enable" | "builtin" | "hash" | "alias" | "unalias"
        | "shopt" | "mapfile" | "readarray" => |_, a, io| {
            let what = match a[0].as_str() {
                "wait" | "jobs" | "fg" | "bg" | "disown" | "kill" | "suspend" => "job control",
                "mapfile" | "readarray" => "arrays",
                other => other,
            };
            io.eprint(&format!("sh: unsupported feature: {what}\n"));
            Err(Flow::Exit(2))
        },
        _ => return None,
    })
}

pub fn is_special(name: &str) -> bool {
    matches!(
        name,
        ":" | "export"
            | "readonly"
            | "unset"
            | "set"
            | "shift"
            | "eval"
            | "source"
            | "."
            | "exit"
            | "return"
            | "break"
            | "continue"
            | "local"
            | "declare"
            | "typeset"
    )
}

/// Processes `echo -e` escapes; returns the text and whether `\c` stopped output.
pub fn echo_escapes(s: &str) -> (String, bool) {
    let mut out = String::new();
    let c: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < c.len() {
        if c[i] == '\\' && i + 1 < c.len() {
            i += 1;
            match c[i] {
                'n' => out.push('\n'),
                't' => out.push('\t'),
                'r' => out.push('\r'),
                'a' => out.push('\x07'),
                'b' => out.push('\x08'),
                'f' => out.push('\x0c'),
                'v' => out.push('\x0b'),
                'e' | 'E' => out.push('\x1b'),
                '\\' => out.push('\\'),
                'c' => return (out, true),
                '0' => {
                    let mut v = 0u32;
                    let mut k = 0;
                    while k < 3 && i + 1 < c.len() && c[i + 1].is_digit(8) {
                        i += 1;
                        v = v * 8 + c[i].to_digit(8).unwrap();
                        k += 1;
                    }
                    out.push(char::from_u32(v).unwrap_or('?'));
                }
                'x' => {
                    let mut v = 0u32;
                    let mut k = 0;
                    while k < 2 && i + 1 < c.len() && c[i + 1].is_ascii_hexdigit() {
                        i += 1;
                        v = v * 16 + c[i].to_digit(16).unwrap();
                        k += 1;
                    }
                    if k == 0 {
                        out.push_str("\\x");
                    } else {
                        out.push(char::from_u32(v).unwrap_or('?'));
                    }
                }
                other => {
                    out.push('\\');
                    out.push(other);
                }
            }
        } else {
            out.push(c[i]);
        }
        i += 1;
    }
    (out, false)
}

fn echo(_: &mut Shell, a: &[String], io: &Io) -> X {
    let mut i = 1;
    let mut nl = true;
    let mut esc = false;
    while i < a.len() {
        let f = &a[i];
        if f.len() > 1 && f.starts_with('-') && f[1..].chars().all(|c| matches!(c, 'n' | 'e' | 'E'))
        {
            for c in f[1..].chars() {
                match c {
                    'n' => nl = false,
                    'e' => esc = true,
                    _ => esc = false,
                }
            }
            i += 1;
        } else {
            break;
        }
    }
    let mut s = a[i..].join(" ");
    if esc {
        let (t, stop) = echo_escapes(&s);
        s = t;
        if stop {
            io.print(&s);
            return Ok(0);
        }
    }
    if nl {
        s.push('\n');
    }
    io.print(&s);
    Ok(0)
}

/// Parses a printf numeric argument the way the shell does (`'c` gives the code of c).
fn num_arg(s: &str) -> Result<i64, ()> {
    let t = s.trim();
    if t.is_empty() {
        return Ok(0);
    }
    if let Some(r) = t.strip_prefix('\'').or_else(|| t.strip_prefix('"')) {
        return Ok(r.chars().next().map(|c| c as i64).unwrap_or(0));
    }
    let (neg, body) = match t.strip_prefix('-') {
        Some(b) => (true, b),
        None => (false, t.strip_prefix('+').unwrap_or(t)),
    };
    let v = if let Some(h) = body.strip_prefix("0x").or_else(|| body.strip_prefix("0X")) {
        i64::from_str_radix(h, 16).map_err(|_| ())?
    } else if body.len() > 1 && body.starts_with('0') {
        i64::from_str_radix(&body[1..], 8).map_err(|_| ())?
    } else {
        body.parse::<i64>().map_err(|_| ())?
    };
    Ok(if neg { -v } else { v })
}

fn float_arg(s: &str) -> Result<f64, ()> {
    let t = s.trim();
    if t.is_empty() {
        return Ok(0.0);
    }
    if let Some(r) = t.strip_prefix('\'') {
        return Ok(r.chars().next().map(|c| c as u32 as f64).unwrap_or(0.0));
    }
    t.parse::<f64>().map_err(|_| ())
}

/// Formats a C-style float with `%e`.
pub fn fmt_exp(v: f64, prec: usize, upper: bool) -> String {
    let s = format!("{:.*e}", prec, v);
    // Rust gives `1.5e3`; C gives `1.500000e+03`.
    let (m, e) = s.split_once('e').unwrap_or((&s, "0"));
    let ev: i32 = e.parse().unwrap_or(0);
    let r = format!("{m}e{}{:02}", if ev < 0 { '-' } else { '+' }, ev.abs());
    if upper {
        r.to_uppercase()
    } else {
        r
    }
}

/// `%g`.
pub fn fmt_g(v: f64, prec: usize, upper: bool, alt: bool) -> String {
    let p = if prec == 0 { 1 } else { prec };
    if v == 0.0 {
        return "0".into();
    }
    let exp = v.abs().log10().floor() as i32;
    let s = if exp < -4 || exp >= p as i32 {
        fmt_exp(v, p - 1, upper)
    } else {
        format!("{:.*}", (p as i32 - 1 - exp).max(0) as usize, v)
    };
    if alt {
        return s;
    }
    // Strip trailing zeros of the fraction.
    if let Some(epos) = s.find(['e', 'E']) {
        let (m, e) = s.split_at(epos);
        let m = if m.contains('.') {
            m.trim_end_matches('0').trim_end_matches('.')
        } else {
            m
        };
        format!("{m}{e}")
    } else if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        s
    }
}

fn pad(s: String, width: usize, left: bool, zero: bool) -> String {
    let n = s.chars().count();
    if n >= width {
        return s;
    }
    let fill = width - n;
    if left {
        format!("{s}{}", " ".repeat(fill))
    } else if zero {
        let (sign, rest) = if s.starts_with('-') || s.starts_with('+') {
            s.split_at(1)
        } else {
            ("", s.as_str())
        };
        format!("{sign}{}{rest}", "0".repeat(fill))
    } else {
        format!("{}{s}", " ".repeat(fill))
    }
}

/// One pass of a printf format over `args` from `*idx`. `shell` enables `%b` and the
/// shell's error reporting. Returns the text and whether an argument error occurred.
pub fn format(fmt: &str, args: &[String], idx: &mut usize, shell: bool) -> (String, bool) {
    let f: Vec<char> = fmt.chars().collect();
    let mut out = String::new();
    let mut bad = false;
    let mut i = 0;
    let next = |idx: &mut usize| -> String {
        let v = args.get(*idx).cloned().unwrap_or_default();
        *idx += 1;
        v
    };
    while i < f.len() {
        let c = f[i];
        if c == '\\' && shell {
            let mut j = i + 1;
            let mut esc = String::from("\\");
            if j < f.len() {
                esc.push(f[j]);
                if f[j] == '0' || f[j] == 'x' || f[j].is_digit(8) {
                    let lim = if f[j] == 'x' { 2 } else { 3 };
                    let mut k = 0;
                    while k < lim
                        && j + 1 < f.len()
                        && (if f[j] == 'x' {
                            f[j + 1].is_ascii_hexdigit()
                        } else {
                            f[j + 1].is_digit(8)
                        })
                    {
                        j += 1;
                        esc.push(f[j]);
                        k += 1;
                    }
                }
            }
            let esc2 = if esc.len() >= 2
                && esc.as_bytes()[1].is_ascii_digit()
                && esc.as_bytes()[1] != b'0'
            {
                format!("\\0{}", &esc[1..])
            } else {
                esc.clone()
            };
            out.push_str(&echo_escapes(&esc2).0);
            i = j + 1;
            continue;
        }
        if c != '%' {
            out.push(c);
            i += 1;
            continue;
        }
        i += 1;
        if i < f.len() && f[i] == '%' {
            out.push('%');
            i += 1;
            continue;
        }
        let (mut left, mut zero, mut plus, mut space, mut alt) =
            (false, false, false, false, false);
        while i < f.len() && "-0+ #".contains(f[i]) {
            match f[i] {
                '-' => left = true,
                '0' => zero = true,
                '+' => plus = true,
                ' ' => space = true,
                _ => alt = true,
            }
            i += 1;
        }
        let mut width = 0usize;
        if i < f.len() && f[i] == '*' {
            let w = num_arg(&next(idx)).unwrap_or(0);
            if w < 0 {
                left = true;
            }
            width = w.unsigned_abs() as usize;
            i += 1;
        }
        while i < f.len() && f[i].is_ascii_digit() {
            width = width * 10 + f[i].to_digit(10).unwrap() as usize;
            i += 1;
        }
        let mut prec: Option<usize> = None;
        if i < f.len() && f[i] == '.' {
            i += 1;
            let mut p = 0usize;
            if i < f.len() && f[i] == '*' {
                p = num_arg(&next(idx)).unwrap_or(0).max(0) as usize;
                i += 1;
            }
            while i < f.len() && f[i].is_ascii_digit() {
                p = p * 10 + f[i].to_digit(10).unwrap() as usize;
                i += 1;
            }
            prec = Some(p);
        }
        while i < f.len() && "hlLqjzt".contains(f[i]) {
            i += 1;
        }
        let conv = match f.get(i) {
            Some(c) => *c,
            None => {
                out.push('%');
                break;
            }
        };
        i += 1;
        let sign = |v: String, neg: bool| {
            if neg {
                v
            } else if plus {
                format!("+{v}")
            } else if space {
                format!(" {v}")
            } else {
                v
            }
        };
        let s = match conv {
            's' => {
                let mut v = next(idx);
                if let Some(p) = prec {
                    v = v.chars().take(p).collect();
                }
                pad(v, width, left, false)
            }
            'b' => {
                let (v, _) = echo_escapes(&next(idx));
                pad(v, width, left, false)
            }
            'c' => {
                let v = next(idx);
                pad(
                    v.chars().next().map(|c| c.to_string()).unwrap_or_default(),
                    width,
                    left,
                    false,
                )
            }
            'd' | 'i' => {
                let a = next(idx);
                let n = num_arg(&a).unwrap_or_else(|_| {
                    bad = true;
                    0
                });
                let mut v = n.unsigned_abs().to_string();
                if let Some(p) = prec {
                    while v.len() < p {
                        v.insert(0, '0');
                    }
                }
                if n < 0 {
                    v.insert(0, '-');
                }
                pad(sign(v, n < 0), width, left, zero && prec.is_none())
            }
            'u' | 'x' | 'X' | 'o' => {
                let a = next(idx);
                let n = num_arg(&a).unwrap_or_else(|_| {
                    bad = true;
                    0
                }) as u64;
                let mut v = match conv {
                    'u' => n.to_string(),
                    'x' => format!("{n:x}"),
                    'X' => format!("{n:X}"),
                    _ => format!("{n:o}"),
                };
                if let Some(p) = prec {
                    while v.len() < p {
                        v.insert(0, '0');
                    }
                }
                if alt && n != 0 {
                    v = match conv {
                        'x' => format!("0x{v}"),
                        'X' => format!("0X{v}"),
                        'o' => format!("0{v}"),
                        _ => v,
                    };
                }
                pad(v, width, left, zero && prec.is_none())
            }
            'f' | 'F' | 'e' | 'E' | 'g' | 'G' => {
                let a = next(idx);
                let n = float_arg(&a).unwrap_or_else(|_| {
                    bad = true;
                    0.0
                });
                let p = prec.unwrap_or(6);
                let v = match conv {
                    'f' | 'F' => format!("{:.*}", p, n),
                    'e' | 'E' => fmt_exp(n, p, conv == 'E'),
                    _ => fmt_g(n, p, conv == 'G', alt),
                };
                let neg = v.starts_with('-');
                pad(sign(v, neg), width, left, zero)
            }
            other => {
                out.push('%');
                out.push(other);
                continue;
            }
        };
        out.push_str(&s);
    }
    (out, bad)
}

fn printf(_: &mut Shell, a: &[String], io: &Io) -> X {
    let mut args = &a[1..];
    if args.first().map(String::as_str) == Some("--") {
        args = &args[1..];
    }
    if args.first().map(String::as_str) == Some("-v") {
        io.eprint("sh: unsupported feature: printf -v\n");
        return Err(Flow::Exit(2));
    }
    let fmt = match args.first() {
        Some(f) => f.clone(),
        None => {
            io.eprint("printf: usage: printf format [arguments]\n");
            return Ok(2);
        }
    };
    let rest = &args[1..];
    let mut idx = 0;
    let mut status = 0;
    loop {
        let before = idx;
        let (s, bad) = format(&fmt, rest, &mut idx, true);
        io.print(&s);
        if bad {
            status = 1;
        }
        if idx >= rest.len() || idx == before {
            break;
        }
    }
    if status != 0 {
        io.eprint("printf: invalid number\n");
    }
    Ok(status)
}

fn cd(sh: &mut Shell, a: &[String], io: &Io) -> X {
    let target = match a.get(1).map(String::as_str) {
        None => sh.get("HOME").unwrap_or_else(|| "/work".into()),
        Some("-") => {
            let o = sh.get("OLDPWD").unwrap_or_else(|| sh.cwd.clone());
            io.print(&format!("{o}\n"));
            o
        }
        Some(t) => t.to_string(),
    };
    let logical = sh.resolve(&target);
    match std::fs::metadata(sh.host(&logical)) {
        Ok(m) if m.is_dir() => {
            let old = sh.cwd.clone();
            sh.cwd = logical.clone();
            let _ = sh.set("OLDPWD", &old);
            let _ = sh.set("PWD", &logical);
            Ok(0)
        }
        Ok(_) => {
            io.eprint(&format!("sh: cd: {target}: Not a directory\n"));
            Ok(1)
        }
        Err(e) => {
            io.eprint(&format!("sh: cd: {target}: {}\n", io_reason(&e)));
            Ok(1)
        }
    }
}

fn assign_args(
    sh: &mut Shell,
    args: &[String],
    io: &Io,
    export: bool,
    readonly: bool,
    local: bool,
) -> i32 {
    let mut st = 0;
    for a in args {
        let (name, value) = match a.split_once('=') {
            Some((n, v)) => (n.to_string(), Some(v.to_string())),
            None => (a.clone(), None),
        };
        if !is_name(&name) {
            io.eprint(&format!("sh: `{a}': not a valid identifier\n"));
            st = 1;
            continue;
        }
        if local {
            sh.make_local(&name);
            if value.is_none() && !sh.vars.contains_key(&name) {
                sh.vars.insert(name.clone(), Default::default());
            }
        }
        if let Some(v) = value {
            if let Err(m) = sh.set(&name, &v) {
                io.eprint(&m);
                st = 1;
                continue;
            }
        }
        let e = sh.vars.entry(name).or_default();
        if export {
            e.exported = true;
        }
        if readonly {
            e.readonly = true;
        }
    }
    st
}

fn quote_value(v: &str) -> String {
    format!(
        "\"{}\"",
        v.replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('$', "\\$")
    )
}

fn export(sh: &mut Shell, a: &[String], io: &Io) -> X {
    let mut args: Vec<String> = a[1..].to_vec();
    let mut unexport = false;
    while let Some(f) = args.first() {
        match f.as_str() {
            "-n" => unexport = true,
            "-p" => {}
            "--" => {
                args.remove(0);
                break;
            }
            f if f.starts_with('-') => {
                io.eprint(&format!("export: unsupported option {f}\n"));
                return Ok(2);
            }
            _ => break,
        }
        args.remove(0);
    }
    if args.is_empty() {
        for (k, v) in sh.exported() {
            io.print(&format!("export {k}={}\n", quote_value(&v)));
        }
        return Ok(0);
    }
    if unexport {
        for n in &args {
            if let Some(v) = sh.vars.get_mut(n) {
                v.exported = false;
            }
        }
        return Ok(0);
    }
    Ok(assign_args(sh, &args, io, true, false, false))
}

fn readonly(sh: &mut Shell, a: &[String], io: &Io) -> X {
    let args: Vec<String> = a[1..].iter().filter(|x| *x != "-p").cloned().collect();
    if args.is_empty() {
        let mut v: Vec<_> = sh
            .vars
            .iter()
            .filter(|(_, v)| v.readonly)
            .map(|(k, v)| (k.clone(), v.value.clone()))
            .collect();
        v.sort();
        for (k, val) in v {
            io.print(&format!("readonly {k}={}\n", quote_value(&val)));
        }
        return Ok(0);
    }
    Ok(assign_args(sh, &args, io, false, true, false))
}

fn local(sh: &mut Shell, a: &[String], io: &Io) -> X {
    if !sh.in_function() {
        io.eprint("sh: local: can only be used in a function\n");
        return Ok(1);
    }
    Ok(assign_args(sh, &a[1..], io, false, false, true))
}

fn declare(sh: &mut Shell, a: &[String], io: &Io) -> X {
    let mut export = false;
    let mut ro = false;
    let mut rest = Vec::new();
    let mut print = false;
    let mut funcs = false;
    for x in &a[1..] {
        if rest.is_empty() && x.starts_with('-') && x.len() > 1 {
            for c in x[1..].chars() {
                match c {
                    'x' => export = true,
                    'r' => ro = true,
                    'i' | 'l' | 'u' | 'g' => {}
                    'p' => print = true,
                    'f' | 'F' => funcs = true,
                    'a' => {
                        io.eprint("sh: unsupported feature: declare -a\n");
                        return Err(Flow::Exit(2));
                    }
                    'A' => {
                        io.eprint("sh: unsupported feature: declare -A\n");
                        return Err(Flow::Exit(2));
                    }
                    o => {
                        io.eprint(&format!("declare: unsupported option -{o}\n"));
                        return Ok(2);
                    }
                }
            }
        } else {
            rest.push(x.clone());
        }
    }
    if funcs {
        let mut names: Vec<_> = sh.funcs.keys().cloned().collect();
        names.sort();
        for n in names {
            if rest.is_empty() || rest.contains(&n) {
                io.print(&format!("declare -f {n}\n"));
            }
        }
        return Ok(0);
    }
    if rest.is_empty() || print {
        let mut v: Vec<_> = sh
            .vars
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        v.sort_by(|a, b| a.0.cmp(&b.0));
        for (k, val) in v {
            if rest.is_empty() || rest.contains(&k) {
                let mut flags = String::new();
                if val.exported {
                    flags.push('x');
                }
                if val.readonly {
                    flags.push('r');
                }
                let flags = if flags.is_empty() {
                    "--".to_string()
                } else {
                    format!("-{flags}")
                };
                io.print(&format!(
                    "declare {flags} {k}={}\n",
                    quote_value(&val.value)
                ));
            }
        }
        return Ok(0);
    }
    let local = sh.in_function();
    Ok(assign_args(sh, &rest, io, export, ro, local))
}

fn unset(sh: &mut Shell, a: &[String], io: &Io) -> X {
    let mut funcs = false;
    let mut st = 0;
    for x in &a[1..] {
        match x.as_str() {
            "-f" => funcs = true,
            "-v" => funcs = false,
            n => {
                if funcs {
                    sh.funcs.remove(n);
                } else if let Err(m) = sh.unset(n) {
                    io.eprint(&m);
                    st = 1;
                }
            }
        }
    }
    Ok(st)
}

fn set(sh: &mut Shell, a: &[String], io: &Io) -> X {
    if a.len() == 1 {
        let mut v: Vec<_> = sh
            .vars
            .iter()
            .map(|(k, v)| (k.clone(), v.value.clone()))
            .collect();
        v.sort();
        for (k, val) in v {
            io.print(&format!("{k}={}\n", quote_value(&val)));
        }
        return Ok(0);
    }
    let mut i = 1;
    while i < a.len() {
        let x = &a[i];
        if x == "--" {
            sh.pos = a[i + 1..].to_vec();
            return Ok(0);
        }
        let on = x.starts_with('-');
        if !(on || x.starts_with('+')) || x.len() < 2 {
            sh.pos = a[i..].to_vec();
            return Ok(0);
        }
        for c in x[1..].chars() {
            match c {
                'e' => sh.opts.errexit = on,
                'u' => sh.opts.nounset = on,
                'x' => sh.opts.xtrace = on,
                'f' | 'h' | 'B' | 'H' | 'C' | 'v' => {}
                'o' => {
                    i += 1;
                    match a.get(i).map(String::as_str) {
                        Some("pipefail") => sh.opts.pipefail = on,
                        Some("errexit") => sh.opts.errexit = on,
                        Some("nounset") => sh.opts.nounset = on,
                        Some("xtrace") => sh.opts.xtrace = on,
                        Some("posix") | Some("noglob") | Some("noclobber") => {}
                        Some(o) => {
                            io.eprint(&format!("sh: set: unsupported option {o}\n"));
                            return Ok(2);
                        }
                        None => {
                            let o = &sh.opts;
                            io.print(&format!(
                                "errexit\t{}\nnounset\t{}\npipefail\t{}\nxtrace\t{}\n",
                                onoff(o.errexit),
                                onoff(o.nounset),
                                onoff(o.pipefail),
                                onoff(o.xtrace)
                            ));
                        }
                    }
                }
                other => {
                    io.eprint(&format!("sh: set: unsupported option -{other}\n"));
                    return Ok(2);
                }
            }
        }
        i += 1;
    }
    Ok(0)
}

fn onoff(b: bool) -> &'static str {
    if b {
        "on"
    } else {
        "off"
    }
}

fn shift(sh: &mut Shell, a: &[String], io: &Io) -> X {
    let n: usize = match a.get(1) {
        Some(s) => match s.parse() {
            Ok(n) => n,
            Err(_) => {
                io.eprint(&format!("sh: shift: {s}: numeric argument required\n"));
                return Ok(1);
            }
        },
        None => 1,
    };
    if n > sh.pos.len() {
        return Ok(1);
    }
    sh.pos.drain(..n);
    Ok(0)
}

fn read(sh: &mut Shell, a: &[String], io: &Io) -> X {
    let mut raw = false;
    let mut names = Vec::new();
    let mut i = 1;
    let mut delim: Option<u8> = None;
    while i < a.len() {
        match a[i].as_str() {
            "-r" => raw = true,
            "-p" => i += 1,
            "-s" => {}
            "-d" => {
                i += 1;
                delim = Some(a.get(i).and_then(|d| d.bytes().next()).unwrap_or(0));
            }
            "-a" => {
                io.eprint("sh: unsupported feature: read -a\n");
                return Err(Flow::Exit(2));
            }
            x if x.starts_with('-') && names.is_empty() && x.len() > 1 => {
                io.eprint(&format!("read: unsupported option {x}\n"));
                return Ok(2);
            }
            x => names.push(x.to_string()),
        }
        i += 1;
    }
    let mut line = Vec::new();
    let mut got = false;
    let mut eof = false;
    loop {
        let piece = match delim {
            None => io.read_line(),
            Some(d) => {
                let mut inp = io.stdin.borrow_mut();
                if inp.pos >= inp.data.len() {
                    None
                } else {
                    let start = inp.pos;
                    let end = inp.data[start..]
                        .iter()
                        .position(|&b| b == d)
                        .map(|p| start + p);
                    let r = match end {
                        Some(e) => {
                            inp.pos = e + 1;
                            inp.data[start..e].to_vec()
                        }
                        None => {
                            inp.pos = inp.data.len();
                            eof = true;
                            inp.data[start..].to_vec()
                        }
                    };
                    Some(r)
                }
            }
        };
        match piece {
            None => {
                eof = true;
                break;
            }
            Some(mut p) => {
                got = true;
                if delim.is_none() {
                    // A last line without a newline still counts but returns failure.
                    let inp = io.stdin.borrow();
                    if inp.pos >= inp.data.len() && !inp.data.ends_with(b"\n") {
                        eof = true;
                    }
                }
                if !raw && p.ends_with(b"\\") && !eof {
                    p.pop();
                    line.extend_from_slice(&p);
                    continue;
                }
                line.extend_from_slice(&p);
                break;
            }
        }
    }
    let text = String::from_utf8_lossy(&line).into_owned();
    let text = if raw {
        text
    } else {
        let mut o = String::new();
        let mut esc = false;
        for c in text.chars() {
            if esc {
                o.push(c);
                esc = false;
            } else if c == '\\' {
                esc = true;
            } else {
                o.push(c);
            }
        }
        o
    };
    if names.is_empty() {
        names.push("REPLY".into());
        let _ = sh.set("REPLY", &text);
    } else {
        let ifs = sh.get("IFS").unwrap_or_else(|| " \t\n".into());
        let is_ifs = |c: char| ifs.contains(c);
        let mut rest = text
            .trim_start_matches(|c: char| is_ifs(c) && c.is_whitespace())
            .to_string();
        for (k, n) in names.iter().enumerate() {
            if k + 1 == names.len() {
                let v = rest
                    .trim_end_matches(|c: char| is_ifs(c) && c.is_whitespace())
                    .to_string();
                if !sh.set_or_report(n, &v) {
                    return Ok(1);
                }
            } else {
                let end = rest.find(is_ifs).unwrap_or(rest.len());
                let v = rest[..end].to_string();
                let mut r = &rest[end..];
                // Skip whitespace delimiters and at most one non-whitespace delimiter.
                r = r.trim_start_matches(|c: char| is_ifs(c) && c.is_whitespace());
                if let Some(c) = r.chars().next() {
                    if is_ifs(c) && !c.is_whitespace() {
                        r = &r[c.len_utf8()..];
                        r = r.trim_start_matches(|c: char| is_ifs(c) && c.is_whitespace());
                    }
                }
                rest = r.to_string();
                if !sh.set_or_report(n, &v) {
                    return Ok(1);
                }
            }
        }
    }
    Ok(if eof || !got { 1 } else { 0 })
}

pub fn is_unary(op: &str) -> bool {
    matches!(
        op,
        "-e" | "-f"
            | "-d"
            | "-s"
            | "-r"
            | "-w"
            | "-x"
            | "-n"
            | "-z"
            | "-L"
            | "-h"
            | "-a"
            | "-b"
            | "-c"
            | "-p"
            | "-S"
            | "-t"
            | "-v"
    )
}

pub fn is_binary(op: &str) -> bool {
    matches!(
        op,
        "=" | "==" | "!=" | "-eq" | "-ne" | "-lt" | "-le" | "-gt" | "-ge" | "-nt" | "-ot" | "-ef"
    )
}

pub fn unary_test(sh: &mut Shell, op: &str, a: &str) -> bool {
    if op == "-n" {
        return !a.is_empty();
    }
    if op == "-z" {
        return a.is_empty();
    }
    if op == "-v" {
        return sh.vars.contains_key(a);
    }
    if op == "-t" {
        return false;
    }
    if a.is_empty() {
        return false;
    }
    let p = sh.path(a);
    let m = std::fs::metadata(&p);
    match op {
        "-e" | "-a" => m.is_ok(),
        "-f" => m.map(|m| m.is_file()).unwrap_or(false),
        "-d" => m.map(|m| m.is_dir()).unwrap_or(false),
        "-s" => m.map(|m| m.len() > 0).unwrap_or(false),
        "-r" | "-w" => m.is_ok(),
        "-x" => m.map(|m| m.is_dir()).unwrap_or(false),
        _ => false,
    }
}

/// Evaluates a binary test; `None` for a malformed number.
pub fn binary_test(sh: &mut Shell, l: &str, op: &str, r: &str) -> Option<bool> {
    Some(match op {
        "=" | "==" => l == r,
        "!=" => l != r,
        "-eq" | "-ne" | "-lt" | "-le" | "-gt" | "-ge" => {
            let a: i64 = l.trim().parse().ok()?;
            let b: i64 = r.trim().parse().ok()?;
            match op {
                "-eq" => a == b,
                "-ne" => a != b,
                "-lt" => a < b,
                "-le" => a <= b,
                "-gt" => a > b,
                _ => a >= b,
            }
        }
        "-nt" | "-ot" => {
            let t = |p: &str| {
                std::fs::metadata(sh.path(p))
                    .and_then(|m| m.modified())
                    .ok()
            };
            match (t(l), t(r)) {
                (Some(a), Some(b)) => {
                    if op == "-nt" {
                        a > b
                    } else {
                        a < b
                    }
                }
                (Some(_), None) => op == "-nt",
                (None, Some(_)) => op == "-ot",
                _ => false,
            }
        }
        "-ef" => sh.resolve(l) == sh.resolve(r),
        _ => return None,
    })
}

struct T<'a> {
    a: &'a [String],
    i: usize,
    err: Option<String>,
}

fn t_or(sh: &mut Shell, t: &mut T) -> bool {
    let mut v = t_and(sh, t);
    while t.i < t.a.len() && t.a[t.i] == "-o" {
        t.i += 1;
        let r = t_and(sh, t);
        v = v || r;
    }
    v
}

fn t_and(sh: &mut Shell, t: &mut T) -> bool {
    let mut v = t_not(sh, t);
    while t.i < t.a.len() && t.a[t.i] == "-a" {
        t.i += 1;
        let r = t_not(sh, t);
        v = v && r;
    }
    v
}

fn t_not(sh: &mut Shell, t: &mut T) -> bool {
    if t.i < t.a.len() && t.a[t.i] == "!" && t.i + 1 < t.a.len() {
        t.i += 1;
        return !t_not(sh, t);
    }
    t_prim(sh, t)
}

fn t_prim(sh: &mut Shell, t: &mut T) -> bool {
    let a = t.a;
    let i = t.i;
    if i >= a.len() {
        t.err = Some("argument expected".into());
        return false;
    }
    if a[i] == "(" {
        t.i += 1;
        let v = t_or(sh, t);
        if t.i < a.len() && a[t.i] == ")" {
            t.i += 1;
        } else {
            t.err = Some("`)' expected".into());
        }
        return v;
    }
    if i + 2 < a.len() && is_binary(&a[i + 1]) {
        t.i += 3;
        match binary_test(sh, &a[i], &a[i + 1], &a[i + 2]) {
            Some(v) => return v,
            None => {
                t.err = Some("integer expression expected".into());
                return false;
            }
        }
    }
    if is_unary(&a[i]) && i + 1 < a.len() {
        t.i += 2;
        return unary_test(sh, &a[i], &a[i + 1]);
    }
    t.i += 1;
    !a[i].is_empty()
}

pub fn test_args(sh: &mut Shell, args: &[String], io: &Io) -> i32 {
    if args.is_empty() {
        return 1;
    }
    let mut t = T {
        a: args,
        i: 0,
        err: None,
    };
    let v = t_or(sh, &mut t);
    if t.err.is_none() && t.i != args.len() {
        t.err = Some(format!("{}: unexpected operator", args[t.i]));
    }
    if let Some(e) = t.err {
        io.eprint(&format!("sh: test: {e}\n"));
        return 2;
    }
    if v {
        0
    } else {
        1
    }
}

fn test(sh: &mut Shell, a: &[String], io: &Io) -> X {
    Ok(test_args(sh, &a[1..], io))
}

fn bracket(sh: &mut Shell, a: &[String], io: &Io) -> X {
    if a.last().map(String::as_str) != Some("]") {
        io.eprint("sh: [: missing `]'\n");
        return Ok(2);
    }
    Ok(test_args(sh, &a[1..a.len() - 1], io))
}

fn ret(sh: &mut Shell, a: &[String], io: &Io) -> X {
    let n = match a.get(1) {
        Some(s) => match s.parse::<i32>() {
            Ok(n) => n & 0xff,
            Err(_) => {
                io.eprint(&format!("sh: return: {s}: numeric argument required\n"));
                2
            }
        },
        None => sh.status,
    };
    Err(Flow::Return(n))
}

fn exit(sh: &mut Shell, a: &[String], io: &Io) -> X {
    let n = match a.get(1) {
        Some(s) => match s.parse::<i32>() {
            Ok(n) => n & 0xff,
            Err(_) => {
                io.eprint(&format!("sh: exit: {s}: numeric argument required\n"));
                2
            }
        },
        None => sh.status,
    };
    Err(Flow::Exit(n))
}

fn loop_ctl(sh: &mut Shell, a: &[String], io: &Io, brk: bool) -> X {
    let n: u32 = a.get(1).and_then(|s| s.parse().ok()).unwrap_or(1).max(1);
    if sh.loops == 0 {
        io.eprint(&format!("sh: {}: only meaningful in a loop\n", a[0]));
        return Ok(0);
    }
    let n = n.min(sh.loops as u32);
    Err(if brk {
        Flow::Break(n)
    } else {
        Flow::Continue(n)
    })
}

fn source(sh: &mut Shell, a: &[String], io: &Io) -> X {
    let f = match a.get(1) {
        Some(f) => f.clone(),
        None => {
            io.eprint("sh: source: filename argument required\n");
            return Ok(2);
        }
    };
    let text = match std::fs::read(sh.path(&f)) {
        Ok(t) => String::from_utf8_lossy(&t).into_owned(),
        Err(e) => {
            io.eprint(&format!("sh: {f}: {}\n", io_reason(&e)));
            return Ok(1);
        }
    };
    let saved = if a.len() > 2 {
        Some(std::mem::replace(&mut sh.pos, a[2..].to_vec()))
    } else {
        None
    };
    let r = sh.eval_source(&text);
    if let Some(p) = saved {
        sh.pos = p;
    }
    match r {
        Err(Flow::Return(n)) => Ok(n),
        other => other,
    }
}

const KEYWORDS: &[&str] = &[
    "if", "then", "elif", "else", "fi", "do", "done", "case", "esac", "while", "until", "for",
    "in", "function", "{", "}", "!", "[[", "]]",
];

fn kind(sh: &Shell, n: &str) -> Option<&'static str> {
    if KEYWORDS.contains(&n) {
        Some("keyword")
    } else if sh.funcs.contains_key(n) {
        Some("function")
    } else if lookup(n).is_some() {
        Some("builtin")
    } else if crate::tools::lookup(n).is_some() {
        Some("toolbox")
    } else {
        None
    }
}

fn type_(sh: &mut Shell, a: &[String], io: &Io) -> X {
    let mut st = 0;
    for n in &a[1..] {
        match kind(sh, n) {
            Some("keyword") => io.print(&format!("{n} is a shell keyword\n")),
            Some("function") => io.print(&format!("{n} is a function\n")),
            Some("builtin") => io.print(&format!("{n} is a shell builtin\n")),
            Some(_) => io.print(&format!("{n} is /bin/{n}\n")),
            None => {
                io.eprint(&format!("sh: type: {n}: not found\n"));
                st = 1;
            }
        }
    }
    Ok(st)
}

fn command(sh: &mut Shell, a: &[String], io: &Io) -> X {
    let mut i = 1;
    let mut v = false;
    while i < a.len() && a[i].starts_with('-') {
        match a[i].as_str() {
            "-v" | "-V" => v = true,
            "-p" => {}
            "--" => {
                i += 1;
                break;
            }
            o => {
                io.eprint(&format!("command: unsupported option {o}\n"));
                return Ok(2);
            }
        }
        i += 1;
    }
    if i >= a.len() {
        return Ok(0);
    }
    if v {
        let n = &a[i];
        return Ok(match kind(sh, n) {
            Some("toolbox") => {
                io.print(&format!("/bin/{n}\n"));
                0
            }
            Some(_) => {
                io.print(&format!("{n}\n"));
                0
            }
            None => 1,
        });
    }
    // Run without looking up functions.
    let name = a[i].as_str();
    if let Some(b) = lookup(name) {
        return b(sh, &a[i..], io);
    }
    if let Some(t) = crate::tools::lookup(name) {
        return Ok(t(sh, &a[i..], io));
    }
    io.eprint(&format!("sh: {name}: command not found\n"));
    Ok(127)
}

fn let_(sh: &mut Shell, a: &[String], io: &Io) -> X {
    if a.len() < 2 {
        io.eprint("sh: let: expression expected\n");
        return Ok(1);
    }
    let mut last = 0;
    for e in &a[1..] {
        last = sh.arith(e)?;
    }
    Ok(if last != 0 { 0 } else { 1 })
}
