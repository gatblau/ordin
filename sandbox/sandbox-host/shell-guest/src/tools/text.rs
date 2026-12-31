//! Text commands of the toolbox (SG-G2-1, SG-G2-2).

use super::{inputs, lines, opts, read_file, s, write_file};
use crate::exec::{Io, Shell};
use crate::regex::{Regex, RegexError};

pub fn cat(sh: &mut Shell, a: &[String], io: &Io) -> i32 {
    let p = match opts(io, "cat", &a[1..], "nu", &[("number", 'n')], false) {
        Some(p) => p,
        None => return 2,
    };
    let (ins, failed) = inputs(sh, io, "cat", &p.args);
    let mut n = 0;
    for (_, d) in ins {
        if p.has('n') {
            for l in lines(&d) {
                n += 1;
                io.print(&format!("{n:6}\t"));
                io.write(l);
                io.write(b"\n");
            }
        } else {
            io.write(&d);
        }
    }
    failed as i32
}

fn count_arg(p: &super::Parsed, io: &Io, cmd: &str) -> Result<(bool, i64, bool), ()> {
    // (bytes?, count, from_start(+N))
    let (bytes, v) = if let Some(c) = p.val('c') {
        (true, c.to_string())
    } else if let Some(n) = p.val('n') {
        (false, n.to_string())
    } else if let Some(n) = p.val('#') {
        (false, n.to_string())
    } else {
        return Ok((false, 10, false));
    };
    let plus = v.starts_with('+');
    match v.trim_start_matches('+').parse::<i64>() {
        Ok(n) => Ok((bytes, n, plus)),
        Err(_) => {
            io.eprint(&format!("{cmd}: invalid number of lines: '{v}'\n"));
            Err(())
        }
    }
}

pub fn head(sh: &mut Shell, a: &[String], io: &Io) -> i32 {
    let p = match opts(
        io,
        "head",
        &a[1..],
        "n:c:qv",
        &[("lines", 'n'), ("bytes", 'c')],
        true,
    ) {
        Some(p) => p,
        None => return 2,
    };
    let (bytes, n, _) = match count_arg(&p, io, "head") {
        Ok(v) => v,
        Err(()) => return 1,
    };
    let (ins, failed) = inputs(sh, io, "head", &p.args);
    let multi = ins.len() > 1;
    for (k, (name, d)) in ins.iter().enumerate() {
        if multi {
            io.print(&format!(
                "{}==> {name} <==\n",
                if k > 0 { "\n" } else { "" }
            ));
        }
        if bytes {
            let take = if n < 0 {
                d.len().saturating_sub((-n) as usize)
            } else {
                (n as usize).min(d.len())
            };
            io.write(&d[..take]);
        } else {
            let ls = lines(d);
            let take = if n < 0 {
                ls.len().saturating_sub((-n) as usize)
            } else {
                (n as usize).min(ls.len())
            };
            for (i, l) in ls.iter().take(take).enumerate() {
                io.write(l);
                if i + 1 < ls.len() || d.ends_with(b"\n") {
                    io.write(b"\n");
                }
            }
        }
    }
    failed as i32
}

pub fn tail(sh: &mut Shell, a: &[String], io: &Io) -> i32 {
    let p = match opts(
        io,
        "tail",
        &a[1..],
        "n:c:qvf",
        &[("lines", 'n'), ("bytes", 'c')],
        true,
    ) {
        Some(p) => p,
        None => return 2,
    };
    if p.has('f') {
        io.eprint("tail: unsupported option -f\n");
        return 2;
    }
    let (bytes, n, plus) = match count_arg(&p, io, "tail") {
        Ok(v) => v,
        Err(()) => return 1,
    };
    let n = n.unsigned_abs() as usize;
    let (ins, failed) = inputs(sh, io, "tail", &p.args);
    let multi = ins.len() > 1;
    for (k, (name, d)) in ins.iter().enumerate() {
        if multi {
            io.print(&format!(
                "{}==> {name} <==\n",
                if k > 0 { "\n" } else { "" }
            ));
        }
        if bytes {
            let start = if plus {
                n.saturating_sub(1).min(d.len())
            } else {
                d.len().saturating_sub(n)
            };
            io.write(&d[start..]);
        } else {
            let ls = lines(d);
            let start = if plus {
                n.saturating_sub(1).min(ls.len())
            } else {
                ls.len().saturating_sub(n)
            };
            for (i, l) in ls.iter().enumerate().skip(start) {
                io.write(l);
                if i + 1 < ls.len() || d.ends_with(b"\n") {
                    io.write(b"\n");
                }
            }
        }
    }
    failed as i32
}

pub fn egrep(sh: &mut Shell, a: &[String], io: &Io) -> i32 {
    let mut v = vec!["grep".to_string(), "-E".to_string()];
    v.extend(a[1..].iter().cloned());
    grep(sh, &v, io)
}

pub fn fgrep(sh: &mut Shell, a: &[String], io: &Io) -> i32 {
    let mut v = vec!["grep".to_string(), "-F".to_string()];
    v.extend(a[1..].iter().cloned());
    grep(sh, &v, io)
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Collects every file under `dir` (logical path), sorted, for `grep -r`.
pub fn walk(sh: &Shell, dir: &str, out: &mut Vec<String>) {
    let host = sh.path(dir);
    let mut names: Vec<String> = match std::fs::read_dir(&host) {
        Ok(rd) => rd
            .filter_map(|e| e.ok())
            .filter_map(|e| e.file_name().into_string().ok())
            .collect(),
        Err(_) => return,
    };
    names.sort();
    for n in names {
        let p = if dir == "." {
            n.clone()
        } else {
            format!("{}/{n}", dir.trim_end_matches('/'))
        };
        let h = sh.path(&p);
        if h.is_symlink() {
            continue;
        }
        if h.is_dir() {
            walk(sh, &p, out);
        } else {
            out.push(p);
        }
    }
}

pub fn grep(sh: &mut Shell, a: &[String], io: &Io) -> i32 {
    let p = match opts(
        io,
        "grep",
        &a[1..],
        "ivclLnhHoqsrRwxEFGe:f:A:B:C:Z",
        &[
            ("ignore-case", 'i'),
            ("invert-match", 'v'),
            ("count", 'c'),
            ("files-with-matches", 'l'),
            ("files-without-match", 'L'),
            ("line-number", 'n'),
            ("no-filename", 'h'),
            ("with-filename", 'H'),
            ("only-matching", 'o'),
            ("quiet", 'q'),
            ("silent", 'q'),
            ("no-messages", 's'),
            ("recursive", 'r'),
            ("word-regexp", 'w'),
            ("line-regexp", 'x'),
            ("extended-regexp", 'E'),
            ("fixed-strings", 'F'),
            ("basic-regexp", 'G'),
            ("regexp", 'e'),
            ("file", 'f'),
            ("after-context", 'A'),
            ("before-context", 'B'),
            ("context", 'C'),
            ("include", 'I'),
        ],
        false,
    ) {
        Some(p) => p,
        None => return 2,
    };
    let mut args = p.args.clone();
    let mut pats: Vec<String> = p.vals('e');
    for f in p.vals('f') {
        match read_file(sh, &f) {
            Ok(d) => pats.extend(lines(&d).iter().map(|l| s(l))),
            Err(e) => {
                io.eprint(&format!("grep: {f}: {e}\n"));
                return 2;
            }
        }
    }
    if pats.is_empty() {
        if args.is_empty() {
            io.eprint("grep: no pattern given\n");
            return 2;
        }
        pats.push(args.remove(0));
    }
    let icase = p.has('i');
    let ext = p.has('E') && !p.has('G');
    let fixed = p.has('F');
    let mut res = Vec::new();
    for pat in &pats {
        // A pattern given with newlines is several patterns.
        for pt in pat.split('\n') {
            let r = if fixed {
                Ok(Regex::literal(pt, icase))
            } else {
                Regex::new(pt, ext, icase)
            };
            match r {
                Ok(r) => res.push(r),
                Err(_) => {
                    io.eprint(&format!("grep: invalid regular expression: {pt}\n"));
                    return 2;
                }
            }
        }
    }
    let ctx = |c: char| p.val(c).and_then(|v| v.parse::<usize>().ok());
    let after = ctx('A').or(ctx('C')).unwrap_or(0);
    let before = ctx('B').or(ctx('C')).unwrap_or(0);
    let recursive = p.has('r') || p.has('R');
    let include: Vec<String> = p.vals('I');
    let mut files = Vec::new();
    let mut failed = false;
    if recursive {
        if args.is_empty() {
            args.push(".".into());
        }
        for f in &args {
            if sh.path(f).is_dir() {
                walk(sh, f, &mut files);
            } else {
                files.push(f.clone());
            }
        }
        if !include.is_empty() {
            files.retain(|f| {
                let base = f.rsplit('/').next().unwrap_or(f);
                include.iter().any(|g| crate::pattern::matches(g, base))
            });
        }
    } else {
        files = args.clone();
    }
    let show_name = if p.has('h') {
        false
    } else {
        p.has('H') || files.len() > 1 || recursive
    };
    let mut any = false;
    let ins: Vec<(String, Result<Vec<u8>, String>)> = if files.is_empty() {
        vec![("(standard input)".into(), Ok(io.read_all()))]
    } else {
        files
            .iter()
            .map(|f| {
                (
                    f.clone(),
                    if f == "-" {
                        Ok(io.read_all())
                    } else {
                        read_file(sh, f)
                    },
                )
            })
            .collect()
    };
    for (name, data) in ins {
        let data = match data {
            Ok(d) => d,
            Err(e) => {
                if !p.has('s') {
                    io.eprint(&format!("grep: {name}: {e}\n"));
                }
                failed = true;
                continue;
            }
        };
        let text = s(&data);
        let ls: Vec<&str> = if text.is_empty() {
            Vec::new()
        } else {
            let mut v: Vec<&str> = text.split('\n').collect();
            if text.ends_with('\n') {
                v.pop();
            }
            v
        };
        let mut count = 0usize;
        let mut last_printed: Option<usize> = None;
        let mut pending_after = 0usize;
        let prefix = |i: usize, sep: char| {
            let mut s = String::new();
            if show_name {
                s.push_str(&name);
                s.push(sep);
            }
            if p.has('n') {
                s.push_str(&(i + 1).to_string());
                s.push(sep);
            }
            s
        };
        for (i, line) in ls.iter().enumerate() {
            let chars: Vec<char> = line.chars().collect();
            let mut spans: Vec<(usize, usize)> = Vec::new();
            let mut matched = false;
            for r in &res {
                let mut from = 0;
                loop {
                    let m = match r.find_at(&chars, from) {
                        Ok(m) => m,
                        Err(RegexError::TooComplex) => {
                            io.eprint("grep: regular expression too complex\n");
                            return 2;
                        }
                        Err(_) => None,
                    };
                    let m = match m {
                        Some(m) => m,
                        None => break,
                    };
                    let ok = if p.has('x') {
                        m.start == 0 && m.end == chars.len()
                    } else if p.has('w') {
                        (m.start == 0 || !is_word_char(chars[m.start - 1]))
                            && (m.end == chars.len() || !is_word_char(chars[m.end]))
                    } else {
                        true
                    };
                    if ok {
                        matched = true;
                        if !p.has('o') {
                            break;
                        }
                        if m.end > m.start {
                            spans.push((m.start, m.end));
                        }
                    }
                    from = if m.end > m.start { m.end } else { m.start + 1 };
                    if from > chars.len() {
                        break;
                    }
                }
                if matched && !p.has('o') {
                    break;
                }
            }
            if matched == p.has('v') {
                if pending_after > 0 && !(p.has('c') || p.has('l') || p.has('L') || p.has('q')) {
                    io.print(&format!("{}{line}\n", prefix(i, '-')));
                    last_printed = Some(i);
                    pending_after -= 1;
                }
                continue;
            }
            count += 1;
            any = true;
            if p.has('q') {
                return 0;
            }
            if p.has('c') || p.has('l') || p.has('L') {
                continue;
            }
            if before > 0 || after > 0 {
                let start = i.saturating_sub(before);
                let from = match last_printed {
                    Some(lp) if lp + 1 >= start => lp + 1,
                    Some(_) => {
                        io.print("--\n");
                        start
                    }
                    None => start,
                };
                for (j, l) in ls.iter().enumerate().take(i).skip(from) {
                    io.print(&format!("{}{l}\n", prefix(j, '-')));
                }
            }
            if p.has('o') {
                spans.sort();
                for (a2, b2) in spans {
                    let t: String = chars[a2..b2].iter().collect();
                    io.print(&format!("{}{t}\n", prefix(i, ':')));
                }
            } else {
                io.print(&format!("{}{line}\n", prefix(i, ':')));
            }
            last_printed = Some(i);
            pending_after = after;
        }
        if p.has('c') {
            if show_name {
                io.print(&format!("{name}:{count}\n"));
            } else {
                io.print(&format!("{count}\n"));
            }
        }
        if p.has('l') && count > 0 {
            io.print(&format!("{name}\n"));
        }
        if p.has('L') && count == 0 {
            io.print(&format!("{name}\n"));
        }
    }
    if failed && !(any && p.has('q')) {
        return 2;
    }
    if p.has('L') {
        return 0;
    }
    if any {
        0
    } else {
        1
    }
}

#[derive(Clone)]
struct Key {
    start: usize,
    end: Option<usize>,
    numeric: bool,
    reverse: bool,
}

fn field_of(line: &str, sep: Option<char>, start: usize, end: Option<usize>) -> String {
    let fields: Vec<&str> = match sep {
        Some(c) => line.split(c).collect(),
        None => {
            // Blank-separated; leading blanks belong to the field.
            let mut v = Vec::new();
            let b = line.as_bytes();
            let mut i = 0;
            while i < b.len() {
                let s0 = i;
                while i < b.len() && (b[i] == b' ' || b[i] == b'\t') {
                    i += 1;
                }
                while i < b.len() && b[i] != b' ' && b[i] != b'\t' {
                    i += 1;
                }
                v.push(&line[s0..i]);
            }
            v
        }
    };
    let s0 = start.saturating_sub(1);
    let e = end.unwrap_or(fields.len()).min(fields.len());
    if s0 >= fields.len() || s0 >= e {
        return String::new();
    }
    let joiner = sep.map(|c| c.to_string()).unwrap_or_default();
    fields[s0..e].join(&joiner)
}

fn num_prefix(s: &str) -> f64 {
    let t = s.trim_start();
    let mut end = 0;
    let b = t.as_bytes();
    if end < b.len() && (b[end] == b'-' || b[end] == b'+') {
        end += 1;
    }
    while end < b.len() && (b[end].is_ascii_digit() || b[end] == b'.') {
        end += 1;
    }
    t[..end].parse().unwrap_or(0.0)
}

pub fn sort(sh: &mut Shell, a: &[String], io: &Io) -> i32 {
    let p = match opts(
        io,
        "sort",
        &a[1..],
        "rnufk:t:so:",
        &[
            ("reverse", 'r'),
            ("numeric-sort", 'n'),
            ("unique", 'u'),
            ("ignore-case", 'f'),
            ("key", 'k'),
            ("field-separator", 't'),
            ("stable", 's'),
            ("output", 'o'),
        ],
        false,
    ) {
        Some(p) => p,
        None => return 2,
    };
    let sep = p.val('t').and_then(|t| t.chars().next());
    let mut keys = Vec::new();
    for k in p.vals('k') {
        let (a1, b1) = match k.split_once(',') {
            Some((x, y)) => (x.to_string(), Some(y.to_string())),
            None => (k.clone(), None),
        };
        let parse = |x: &str| -> (Option<usize>, bool, bool) {
            let digits: String = x.chars().take_while(|c| c.is_ascii_digit()).collect();
            let mods = &x[digits.len()..];
            (digits.parse().ok(), mods.contains('n'), mods.contains('r'))
        };
        let (s0, n0, r0) = parse(&a1);
        let (e0, n1, r1) = match &b1 {
            Some(b) => parse(b),
            None => (None, false, false),
        };
        match s0 {
            Some(s0) if s0 > 0 => keys.push(Key {
                start: s0,
                end: e0,
                numeric: n0 || n1,
                reverse: r0 || r1,
            }),
            _ => {
                io.eprint(&format!("sort: invalid key: {k}\n"));
                return 2;
            }
        }
    }
    let (ins, failed) = inputs(sh, io, "sort", &p.args);
    let mut all: Vec<String> = Vec::new();
    for (_, d) in &ins {
        all.extend(lines(d).iter().map(|l| s(l)));
    }
    let numeric = p.has('n');
    let fold = p.has('f');
    let cmp_str = |x: &str, y: &str, num: bool| -> std::cmp::Ordering {
        if num {
            num_prefix(x)
                .partial_cmp(&num_prefix(y))
                .unwrap_or(std::cmp::Ordering::Equal)
        } else if fold {
            x.to_lowercase().cmp(&y.to_lowercase())
        } else {
            x.cmp(y)
        }
    };
    let cmp = |x: &String, y: &String| -> std::cmp::Ordering {
        if keys.is_empty() {
            return cmp_str(x, y, numeric);
        }
        for k in &keys {
            let fx = field_of(x, sep, k.start, k.end);
            let fy = field_of(y, sep, k.start, k.end);
            let mut o = cmp_str(&fx, &fy, numeric || k.numeric);
            if k.reverse {
                o = o.reverse();
            }
            if o != std::cmp::Ordering::Equal {
                return o;
            }
        }
        std::cmp::Ordering::Equal
    };
    let stable = p.has('s') || p.has('u');
    all.sort_by(|x, y| {
        let o = cmp(x, y);
        if o == std::cmp::Ordering::Equal && !stable {
            x.cmp(y)
        } else {
            o
        }
    });
    if p.has('r') {
        all.reverse();
    }
    if p.has('u') {
        all.dedup_by(|y, x| cmp(x, y) == std::cmp::Ordering::Equal);
    }
    let mut outb = String::new();
    for l in all {
        outb.push_str(&l);
        outb.push('\n');
    }
    if let Some(o) = p.val('o') {
        if let Err(e) = write_file(sh, o, outb.as_bytes()) {
            io.eprint(&format!("sort: {o}: {e}\n"));
            return 2;
        }
    } else {
        io.print(&outb);
    }
    if failed {
        2
    } else {
        0
    }
}

pub fn uniq(sh: &mut Shell, a: &[String], io: &Io) -> i32 {
    let p = match opts(
        io,
        "uniq",
        &a[1..],
        "cdui",
        &[
            ("count", 'c'),
            ("repeated", 'd'),
            ("unique", 'u'),
            ("ignore-case", 'i'),
        ],
        false,
    ) {
        Some(p) => p,
        None => return 2,
    };
    let (input, output) = (p.args.first().cloned(), p.args.get(1).cloned());
    let (ins, failed) = inputs(sh, io, "uniq", &input.into_iter().collect::<Vec<_>>());
    if failed {
        return 1;
    }
    let data = ins.into_iter().next().map(|x| x.1).unwrap_or_default();
    let ls: Vec<String> = lines(&data).iter().map(|l| s(l)).collect();
    let eq = |x: &str, y: &str| {
        if p.has('i') {
            x.to_lowercase() == y.to_lowercase()
        } else {
            x == y
        }
    };
    let mut out = String::new();
    let mut i = 0;
    while i < ls.len() {
        let mut j = i + 1;
        while j < ls.len() && eq(&ls[i], &ls[j]) {
            j += 1;
        }
        let n = j - i;
        let show = (!p.has('d') || n > 1) && (!p.has('u') || n == 1);
        if show {
            if p.has('c') {
                out.push_str(&format!("{n:7} {}\n", ls[i]));
            } else {
                out.push_str(&ls[i]);
                out.push('\n');
            }
        }
        i = j;
    }
    match output {
        Some(o) => {
            if let Err(e) = write_file(sh, &o, out.as_bytes()) {
                io.eprint(&format!("uniq: {o}: {e}\n"));
                return 1;
            }
        }
        None => io.print(&out),
    }
    0
}

/// Parses a `cut` list (`1,3-5,7-`) into 1-based inclusive ranges.
fn parse_list(l: &str) -> Option<Vec<(usize, usize)>> {
    let mut v = Vec::new();
    for part in l.split(',') {
        let (a, b) = match part.split_once('-') {
            Some((a, b)) => (
                if a.is_empty() { 1 } else { a.parse().ok()? },
                if b.is_empty() {
                    usize::MAX
                } else {
                    b.parse().ok()?
                },
            ),
            None => {
                let n = part.parse().ok()?;
                (n, n)
            }
        };
        if a == 0 || b < a {
            return None;
        }
        v.push((a, b));
    }
    Some(v)
}

pub fn cut(sh: &mut Shell, a: &[String], io: &Io) -> i32 {
    let p = match opts(
        io,
        "cut",
        &a[1..],
        "d:f:c:b:sC",
        &[
            ("delimiter", 'd'),
            ("fields", 'f'),
            ("characters", 'c'),
            ("bytes", 'b'),
            ("only-delimited", 's'),
            ("complement", 'C'),
            ("output-delimiter", 'O'),
        ],
        false,
    ) {
        Some(p) => p,
        None => return 2,
    };
    let (list, mode) = if let Some(f) = p.val('f') {
        (f, 'f')
    } else if let Some(c) = p.val('c') {
        (c, 'c')
    } else if let Some(b) = p.val('b') {
        (b, 'c')
    } else {
        io.eprint("cut: you must specify a list of bytes, characters, or fields\n");
        return 2;
    };
    let ranges = match parse_list(list) {
        Some(r) => r,
        None => {
            io.eprint(&format!("cut: invalid list: {list}\n"));
            return 2;
        }
    };
    let compl = p.has('C');
    let sel = |i: usize| ranges.iter().any(|(a, b)| i >= *a && i <= *b) != compl;
    let delim = p
        .val('d')
        .map(|d| d.chars().next().unwrap_or('\t'))
        .unwrap_or('\t');
    let (ins, failed) = inputs(sh, io, "cut", &p.args);
    for (_, d) in ins {
        for l in lines(&d) {
            let line = s(l);
            if mode == 'f' {
                if !line.contains(delim) {
                    if !p.has('s') {
                        io.print(&format!("{line}\n"));
                    }
                    continue;
                }
                let parts: Vec<&str> = line.split(delim).collect();
                let picked: Vec<&str> = parts
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| sel(i + 1))
                    .map(|(_, x)| *x)
                    .collect();
                io.print(&format!("{}\n", picked.join(&delim.to_string())));
            } else {
                let picked: String = line
                    .chars()
                    .enumerate()
                    .filter(|(i, _)| sel(i + 1))
                    .map(|(_, c)| c)
                    .collect();
                io.print(&format!("{picked}\n"));
            }
        }
    }
    failed as i32
}

/// Expands a `tr` set: ranges, classes and escapes.
fn tr_set(spec: &str) -> Vec<char> {
    let c: Vec<char> = spec.chars().collect();
    let mut raw = Vec::new();
    let mut i = 0;
    let unesc = |c: char| match c {
        'n' => '\n',
        't' => '\t',
        'r' => '\r',
        '\\' => '\\',
        other => other,
    };
    while i < c.len() {
        if c[i] == '[' && c.get(i + 1) == Some(&':') {
            if let Some(end) =
                (i + 2..c.len().saturating_sub(1)).find(|&k| c[k] == ':' && c[k + 1] == ']')
            {
                let name: String = c[i + 2..end].iter().collect();
                for code in 0u32..128 {
                    let ch = char::from_u32(code).unwrap();
                    if crate::pattern::class_name(&name, ch) {
                        raw.push(ch);
                    }
                }
                i = end + 2;
                continue;
            }
        }
        let mut ch = c[i];
        if ch == '\\' && i + 1 < c.len() {
            i += 1;
            ch = unesc(c[i]);
        }
        if i + 2 < c.len() && c[i + 1] == '-' {
            let mut hi = c[i + 2];
            let mut adv = 3;
            if hi == '\\' && i + 3 < c.len() {
                hi = unesc(c[i + 3]);
                adv = 4;
            }
            if hi >= ch {
                for code in ch as u32..=hi as u32 {
                    if let Some(x) = char::from_u32(code) {
                        raw.push(x);
                    }
                }
                i += adv;
                continue;
            }
        }
        raw.push(ch);
        i += 1;
    }
    raw
}

pub fn tr(_sh: &mut Shell, a: &[String], io: &Io) -> i32 {
    let p = match opts(
        io,
        "tr",
        &a[1..],
        "dscC",
        &[
            ("delete", 'd'),
            ("squeeze-repeats", 's'),
            ("complement", 'c'),
        ],
        false,
    ) {
        Some(p) => p,
        None => return 2,
    };
    let compl = p.has('c') || p.has('C');
    let set1 = match p.args.first() {
        Some(s1) => tr_set(s1),
        None => {
            io.eprint("tr: missing operand\n");
            return 1;
        }
    };
    let set2 = p.args.get(1).map(|s2| tr_set(s2)).unwrap_or_default();
    let in1 = |c: char| set1.contains(&c) != compl;
    let text = s(&io.read_all());
    let mut out = String::with_capacity(text.len());
    let mut last: Option<char> = None;
    let squeeze_set: &[char] = if p.has('d') || set2.is_empty() {
        &set1
    } else {
        &set2
    };
    for ch in text.chars() {
        let mapped = if p.has('d') {
            if in1(ch) {
                continue;
            }
            Some(ch)
        } else if !set2.is_empty() && in1(ch) {
            if compl {
                Some(*set2.last().unwrap())
            } else {
                let idx = set1.iter().position(|&x| x == ch).unwrap();
                Some(*set2.get(idx).unwrap_or_else(|| set2.last().unwrap()))
            }
        } else {
            Some(ch)
        };
        let m = mapped.unwrap();
        if p.has('s') {
            let in_sq = if p.has('d') || set2.is_empty() {
                in1(m)
            } else {
                squeeze_set.contains(&m)
            };
            if in_sq && last == Some(m) {
                continue;
            }
        }
        last = Some(m);
        out.push(m);
    }
    io.print(&out);
    0
}

pub fn wc(sh: &mut Shell, a: &[String], io: &Io) -> i32 {
    let p = match opts(
        io,
        "wc",
        &a[1..],
        "lwcm",
        &[
            ("lines", 'l'),
            ("words", 'w'),
            ("bytes", 'c'),
            ("chars", 'm'),
        ],
        false,
    ) {
        Some(p) => p,
        None => return 2,
    };
    let (mut l, mut w, mut c, mut m) = (p.has('l'), p.has('w'), p.has('c'), p.has('m'));
    if !(l || w || c || m) {
        l = true;
        w = true;
        c = true;
        m = false;
    }
    let cols = [l, w, c, m].iter().filter(|x| **x).count();
    let (ins, failed) = inputs(sh, io, "wc", &p.args);
    let named = !p.args.is_empty();
    let mut tot = [0usize; 4];
    let mut rows = Vec::new();
    for (name, d) in &ins {
        let t = s(d);
        let counts = [
            d.iter().filter(|&&b| b == b'\n').count(),
            t.split_whitespace().count(),
            d.len(),
            t.chars().count(),
        ];
        for i in 0..4 {
            tot[i] += counts[i];
        }
        rows.push((name.clone(), counts));
    }
    if ins.len() > 1 {
        rows.push(("total".into(), tot));
    }
    for (name, counts) in rows {
        let mut parts = Vec::new();
        for (i, on) in [l, w, c, m].iter().enumerate() {
            if *on {
                parts.push(counts[i]);
            }
        }
        let body = if cols == 1 {
            parts[0].to_string()
        } else {
            parts
                .iter()
                .map(|n| format!("{n:7}"))
                .collect::<Vec<_>>()
                .join(" ")
        };
        if named {
            io.print(&format!("{body} {name}\n"));
        } else {
            io.print(&format!("{body}\n"));
        }
    }
    failed as i32
}

pub fn basename(_sh: &mut Shell, a: &[String], io: &Io) -> i32 {
    let p = match a.get(1) {
        Some(p) => p,
        None => {
            io.eprint("basename: missing operand\n");
            return 1;
        }
    };
    let t = p.trim_end_matches('/');
    let mut b = if t.is_empty() && p.starts_with('/') {
        "/".to_string()
    } else {
        t.rsplit('/').next().unwrap_or("").to_string()
    };
    if let Some(suf) = a.get(2) {
        if b != *suf {
            if let Some(x) = b.strip_suffix(suf.as_str()) {
                b = x.to_string();
            }
        }
    }
    io.print(&format!("{b}\n"));
    0
}

pub fn dirname(_sh: &mut Shell, a: &[String], io: &Io) -> i32 {
    let p = match a.get(1) {
        Some(p) => p,
        None => {
            io.eprint("dirname: missing operand\n");
            return 1;
        }
    };
    let t = p.trim_end_matches('/');
    let d = match t.rfind('/') {
        Some(0) => "/".to_string(),
        Some(i) => t[..i].trim_end_matches('/').to_string(),
        None => {
            if p.starts_with('/') {
                "/".into()
            } else {
                ".".into()
            }
        }
    };
    io.print(&format!("{d}\n"));
    0
}

pub fn realpath(sh: &mut Shell, a: &[String], io: &Io) -> i32 {
    for p in &a[1..] {
        io.print(&format!("{}\n", sh.resolve(p)));
    }
    0
}

fn parse_num(s: &str) -> Option<f64> {
    s.parse().ok()
}

pub fn seq(_sh: &mut Shell, a: &[String], io: &Io) -> i32 {
    let mut sep = "\n".to_string();
    let mut width = false;
    let mut nums = Vec::new();
    let mut i = 1;
    while i < a.len() {
        match a[i].as_str() {
            "-s" => {
                i += 1;
                sep = a.get(i).cloned().unwrap_or_default();
            }
            "-w" => width = true,
            x if x.starts_with("-s") => sep = x[2..].to_string(),
            x => nums.push(x.to_string()),
        }
        i += 1;
    }
    let vals: Option<Vec<f64>> = nums.iter().map(|n| parse_num(n)).collect();
    let vals = match vals {
        Some(v) if !v.is_empty() && v.len() <= 3 => v,
        _ => {
            io.eprint("seq: invalid arguments\n");
            return 1;
        }
    };
    let (first, inc, last) = match vals.len() {
        1 => (1.0, 1.0, vals[0]),
        2 => (vals[0], 1.0, vals[1]),
        _ => (vals[0], vals[1], vals[2]),
    };
    if inc == 0.0 {
        io.eprint("seq: invalid Zero increment value\n");
        return 1;
    }
    let decimals = nums
        .iter()
        .map(|n| n.split_once('.').map(|(_, f)| f.len()).unwrap_or(0))
        .max()
        .unwrap_or(0);
    let fmt = |v: f64| {
        if decimals == 0 {
            format!("{}", v.round() as i64)
        } else {
            format!("{:.*}", decimals, v)
        }
    };
    let wmax = if width {
        fmt(first).len().max(fmt(last).len())
    } else {
        0
    };
    let mut out = Vec::new();
    let mut k = 0u64;
    loop {
        let v = first + inc * k as f64;
        if (inc > 0.0 && v > last + 1e-9) || (inc < 0.0 && v < last - 1e-9) {
            break;
        }
        let mut t = fmt(v);
        if width && t.len() < wmax {
            let neg = t.starts_with('-');
            let digits = t.trim_start_matches('-').to_string();
            t = format!(
                "{}{}{}",
                if neg { "-" } else { "" },
                "0".repeat(wmax - t.len()),
                digits
            );
        }
        out.push(t);
        k += 1;
    }
    if !out.is_empty() {
        io.print(&out.join(&sep));
        io.print("\n");
    }
    0
}

pub fn tee(sh: &mut Shell, a: &[String], io: &Io) -> i32 {
    let p = match opts(io, "tee", &a[1..], "a", &[("append", 'a')], false) {
        Some(p) => p,
        None => return 2,
    };
    let data = io.read_all();
    io.write(&data);
    let mut st = 0;
    for f in &p.args {
        let r = if p.has('a') {
            use std::io::Write;
            std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(sh.path(f))
                .and_then(|mut h| h.write_all(&data))
                .map_err(|e| crate::exec::io_reason(&e))
        } else {
            write_file(sh, f, &data)
        };
        if let Err(e) = r {
            io.eprint(&format!("tee: {f}: {e}\n"));
            st = 1;
        }
    }
    st
}

/// Splits `xargs` input into items: blanks and newlines separate; quotes and `\` escape.
fn xargs_items(t: &str) -> Vec<String> {
    let mut v = Vec::new();
    let mut cur = String::new();
    let mut has = false;
    let mut q: Option<char> = None;
    let mut esc = false;
    for c in t.chars() {
        if esc {
            cur.push(c);
            esc = false;
            continue;
        }
        match q {
            Some(qc) => {
                if c == qc {
                    q = None;
                } else {
                    cur.push(c);
                }
            }
            None => match c {
                '\\' => {
                    esc = true;
                    has = true;
                }
                '\'' | '"' => {
                    q = Some(c);
                    has = true;
                }
                ' ' | '\t' | '\n' => {
                    if has || !cur.is_empty() {
                        v.push(std::mem::take(&mut cur));
                        has = false;
                    }
                }
                _ => cur.push(c),
            },
        }
    }
    if has || !cur.is_empty() {
        v.push(cur);
    }
    v
}

pub fn xargs(sh: &mut Shell, a: &[String], io: &Io) -> i32 {
    let mut i = 1;
    let mut n: Option<usize> = None;
    let mut repl: Option<String> = None;
    let mut nul = false;
    let mut no_empty = false;
    while i < a.len() && a[i].starts_with('-') && a[i].len() > 1 {
        match a[i].as_str() {
            "-n" => {
                i += 1;
                n = a.get(i).and_then(|v| v.parse().ok());
            }
            "-I" => {
                i += 1;
                repl = a.get(i).cloned();
            }
            "-0" | "--null" => nul = true,
            "-r" | "--no-run-if-empty" => no_empty = true,
            x if x.starts_with("-n") => n = x[2..].parse().ok(),
            x if x.starts_with("-I") => repl = Some(x[2..].to_string()),
            "--" => {
                i += 1;
                break;
            }
            x => {
                io.eprint(&format!("xargs: unsupported option {x}\n"));
                return 2;
            }
        }
        i += 1;
    }
    let cmd: Vec<String> = if i < a.len() {
        a[i..].to_vec()
    } else {
        vec!["echo".into()]
    };
    let data = s(&io.read_all());
    let items: Vec<String> = if repl.is_some() {
        data.lines()
            .map(|l| l.trim_start().to_string())
            .filter(|l| !l.is_empty())
            .collect()
    } else if nul {
        data.split('\0')
            .filter(|x| !x.is_empty())
            .map(str::to_string)
            .collect()
    } else {
        xargs_items(&data)
    };
    let mut runs: Vec<Vec<String>> = Vec::new();
    if let Some(r) = &repl {
        for it in &items {
            runs.push(cmd.iter().map(|c| c.replace(r.as_str(), it)).collect());
        }
    } else {
        let chunk = n.unwrap_or(usize::MAX).max(1);
        if items.is_empty() {
            if !no_empty {
                runs.push(cmd.clone());
            }
        } else {
            for c in items.chunks(chunk.min(items.len())) {
                let mut v = cmd.clone();
                v.extend(c.iter().cloned());
                runs.push(v);
            }
        }
    }
    let mut st = 0;
    let saved = sh.io.clone();
    sh.io = io.clone();
    sh.io.stdin = crate::exec::input(Vec::new());
    for r in runs {
        match sh.run_command(&r, Vec::new()) {
            Ok(127) => {
                st = 127;
                break;
            }
            Ok(0) => {}
            Ok(_) => st = 123,
            Err(_) => {
                st = 1;
                break;
            }
        }
    }
    sh.io = saved;
    st
}

pub fn rev(sh: &mut Shell, a: &[String], io: &Io) -> i32 {
    let (ins, failed) = inputs(sh, io, "rev", &a[1..]);
    for (_, d) in ins {
        for l in lines(&d) {
            let r: String = s(l).chars().rev().collect();
            io.print(&format!("{r}\n"));
        }
    }
    failed as i32
}

pub fn nl(sh: &mut Shell, a: &[String], io: &Io) -> i32 {
    let (ins, failed) = inputs(sh, io, "nl", &a[1..]);
    let mut n = 0;
    for (_, d) in ins {
        for l in lines(&d) {
            if l.is_empty() {
                io.print("       \n");
            } else {
                n += 1;
                io.print(&format!("{n:6}\t{}\n", s(l)));
            }
        }
    }
    failed as i32
}

pub fn paste(sh: &mut Shell, a: &[String], io: &Io) -> i32 {
    let p = match opts(
        io,
        "paste",
        &a[1..],
        "d:s",
        &[("delimiters", 'd'), ("serial", 's')],
        false,
    ) {
        Some(p) => p,
        None => return 2,
    };
    let delims: Vec<char> = {
        let d = p.val('d').unwrap_or("\t");
        let (t, _) = crate::builtins::echo_escapes(d);
        let v: Vec<char> = t.chars().collect();
        if v.is_empty() {
            vec!['\t']
        } else {
            v
        }
    };
    let (ins, failed) = inputs(sh, io, "paste", &p.args);
    let cols: Vec<Vec<String>> = ins
        .iter()
        .map(|(_, d)| lines(d).iter().map(|l| s(l)).collect())
        .collect();
    if p.has('s') {
        for c in cols {
            let mut line = String::new();
            for (i, x) in c.iter().enumerate() {
                if i > 0 {
                    line.push(delims[(i - 1) % delims.len()]);
                }
                line.push_str(x);
            }
            io.print(&format!("{line}\n"));
        }
    } else {
        let rows = cols.iter().map(|c| c.len()).max().unwrap_or(0);
        for r in 0..rows {
            let mut line = String::new();
            for (i, c) in cols.iter().enumerate() {
                if i > 0 {
                    line.push(delims[(i - 1) % delims.len()]);
                }
                line.push_str(c.get(r).map(String::as_str).unwrap_or(""));
            }
            io.print(&format!("{line}\n"));
        }
    }
    failed as i32
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn b64_encode(d: &[u8]) -> String {
    let mut o = String::with_capacity(d.len().div_ceil(3) * 4);
    for c in d.chunks(3) {
        let b = [c[0], *c.get(1).unwrap_or(&0), *c.get(2).unwrap_or(&0)];
        let n = (b[0] as u32) << 16 | (b[1] as u32) << 8 | b[2] as u32;
        o.push(B64[(n >> 18) as usize & 63] as char);
        o.push(B64[(n >> 12) as usize & 63] as char);
        o.push(if c.len() > 1 {
            B64[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        o.push(if c.len() > 2 {
            B64[n as usize & 63] as char
        } else {
            '='
        });
    }
    o
}

pub fn b64_decode(t: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut buf = 0u32;
    let mut bits = 0;
    for c in t.bytes() {
        if c.is_ascii_whitespace() {
            continue;
        }
        if c == b'=' {
            break;
        }
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return None,
        } as u32;
        buf = buf << 6 | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
            buf &= (1 << bits) - 1;
        }
    }
    Some(out)
}

pub fn base64(sh: &mut Shell, a: &[String], io: &Io) -> i32 {
    let p = match opts(
        io,
        "base64",
        &a[1..],
        "dw:i",
        &[("decode", 'd'), ("wrap", 'w'), ("ignore-garbage", 'i')],
        false,
    ) {
        Some(p) => p,
        None => return 2,
    };
    let (ins, failed) = inputs(sh, io, "base64", &p.args);
    if failed {
        return 1;
    }
    let data: Vec<u8> = ins.into_iter().flat_map(|x| x.1).collect();
    if p.has('d') {
        match b64_decode(&s(&data)) {
            Some(d) => io.write(&d),
            None => {
                io.eprint("base64: invalid input\n");
                return 1;
            }
        }
        return 0;
    }
    let wrap: usize = p.val('w').and_then(|w| w.parse().ok()).unwrap_or(76);
    let e = b64_encode(&data);
    if wrap == 0 {
        io.print(&e);
        io.print("\n");
    } else {
        for chunk in e.as_bytes().chunks(wrap) {
            io.write(chunk);
            io.write(b"\n");
        }
        if e.is_empty() {
            io.write(b"");
        }
    }
    0
}

pub fn sleep(_sh: &mut Shell, a: &[String], io: &Io) -> i32 {
    let mut total = 0.0f64;
    for x in &a[1..] {
        let (num, mul) = match x.chars().last() {
            Some('s') => (&x[..x.len() - 1], 1.0),
            Some('m') => (&x[..x.len() - 1], 60.0),
            Some('h') => (&x[..x.len() - 1], 3600.0),
            _ => (x.as_str(), 1.0),
        };
        match num.parse::<f64>() {
            Ok(v) if v >= 0.0 => total += v * mul,
            _ => {
                io.eprint(&format!("sleep: invalid time interval '{x}'\n"));
                return 1;
            }
        }
    }
    // Short slices, so the run's deadline can stop the guest between them.
    let deadline =
        std::time::Instant::now() + std::time::Duration::from_secs_f64(total.min(86_400.0));
    while std::time::Instant::now() < deadline {
        let left = deadline - std::time::Instant::now();
        std::thread::sleep(left.min(std::time::Duration::from_millis(50)));
    }
    0
}

pub fn env(sh: &mut Shell, a: &[String], io: &Io) -> i32 {
    let mut i = 1;
    let mut temp = Vec::new();
    while i < a.len() {
        match a[i].split_once('=') {
            Some((n, v)) if crate::parse::is_name(n) => temp.push((n.to_string(), v.to_string())),
            _ => break,
        }
        i += 1;
    }
    if i < a.len() {
        if a[i].starts_with('-') {
            io.eprint(&format!("env: unsupported option {}\n", a[i]));
            return 2;
        }
        let saved = sh.io.clone();
        sh.io = io.clone();
        let r = sh.run_command(&a[i..], temp);
        sh.io = saved;
        return r.unwrap_or(1);
    }
    let mut vars = sh.exported();
    for (n, v) in temp {
        vars.retain(|(k, _)| *k != n);
        vars.push((n, v));
    }
    vars.sort();
    for (k, v) in vars {
        io.print(&format!("{k}={v}\n"));
    }
    0
}

pub fn printenv(sh: &mut Shell, a: &[String], io: &Io) -> i32 {
    let vars = sh.exported();
    if a.len() == 1 {
        for (k, v) in vars {
            io.print(&format!("{k}={v}\n"));
        }
        return 0;
    }
    let mut st = 0;
    for n in &a[1..] {
        match vars.iter().find(|(k, _)| k == n) {
            Some((_, v)) => io.print(&format!("{v}\n")),
            None => st = 1,
        }
    }
    st
}

pub fn yes(_sh: &mut Shell, a: &[String], io: &Io) -> i32 {
    // SG-AS-4: an unbounded producer is stopped by the run's limits.
    let line = if a.len() > 1 {
        a[1..].join(" ")
    } else {
        "y".into()
    };
    let chunk = format!("{line}\n").repeat(1024);
    loop {
        io.print(&chunk);
    }
}
