//! `sed` (SG-G2-2): `-n -e -f -E -r -i`; commands `s y d p q Q n N a i c = { } !` and the
//! hold-space commands `h H g G x`; addresses `N`, `$`, `/re/`, `N,M`, `addr,+N`.

use super::{inputs, lines, opts, read_file, s, write_file};
use crate::exec::{Io, Shell};
use crate::regex::{Regex, RegexError};

#[derive(Clone)]
enum Addr {
    Line(usize),
    Last,
    Re(Option<Regex>),
    Plus(usize),
}

#[derive(Clone)]
enum Repl {
    Lit(String),
    Group(usize),
}

#[derive(Clone)]
enum Kind {
    Subst {
        re: Option<Regex>,
        repl: Vec<Repl>,
        global: bool,
        nth: usize,
        print: bool,
    },
    Trans(Vec<char>, Vec<char>),
    Delete,
    Print,
    Quit(bool),
    Next,
    AppendNext,
    Append(String),
    Insert(String),
    Change(String),
    LineNo,
    Open(usize),
    Close,
    Hold(char),
}

#[derive(Clone)]
struct Cmd {
    a1: Option<Addr>,
    a2: Option<Addr>,
    neg: bool,
    kind: Kind,
}

struct P<'a> {
    c: Vec<char>,
    i: usize,
    ext: bool,
    last_re: &'a mut Option<Regex>,
}

impl P<'_> {
    fn peek(&self) -> Option<char> {
        self.c.get(self.i).copied()
    }
    fn ws(&mut self) {
        while matches!(self.peek(), Some(' ') | Some('\t')) {
            self.i += 1;
        }
    }
    fn num(&mut self) -> Option<usize> {
        let st = self.i;
        while self.peek().is_some_and(|c| c.is_ascii_digit()) {
            self.i += 1;
        }
        if st == self.i {
            return None;
        }
        self.c[st..self.i].iter().collect::<String>().parse().ok()
    }
    /// Reads up to an unescaped `delim`; `\delim` becomes `delim`, `\n` a newline.
    fn delimited(&mut self, delim: char, regex: bool) -> Result<String, String> {
        let mut out = String::new();
        loop {
            let c = self.peek().ok_or("unterminated `s' command")?;
            self.i += 1;
            if c == delim {
                return Ok(out);
            }
            if c == '\\' {
                let n = self.peek().ok_or("unterminated `s' command")?;
                self.i += 1;
                if n == delim {
                    out.push(n);
                } else if n == 'n' && regex {
                    out.push('\n');
                } else {
                    out.push('\\');
                    out.push(n);
                }
            } else {
                out.push(c);
            }
        }
    }
    fn regex(&mut self, src: &str, icase: bool) -> Result<Option<Regex>, String> {
        if src.is_empty() {
            return Ok(None); // the last regex used
        }
        let r = Regex::new(src, self.ext, icase)
            .map_err(|_| format!("invalid regular expression: {src}"))?;
        *self.last_re = Some(r.clone());
        Ok(Some(r))
    }
    fn addr(&mut self) -> Result<Option<Addr>, String> {
        match self.peek() {
            Some(c) if c.is_ascii_digit() => Ok(self.num().map(Addr::Line)),
            Some('$') => {
                self.i += 1;
                Ok(Some(Addr::Last))
            }
            Some('/') | Some('\\') => {
                let d = if self.peek() == Some('\\') {
                    self.i += 1;
                    let d = self.peek().ok_or("bad address")?;
                    self.i += 1;
                    d
                } else {
                    self.i += 1;
                    '/'
                };
                let src = self.delimited(d, true)?;
                let mut icase = false;
                if self.peek() == Some('I') {
                    icase = true;
                    self.i += 1;
                }
                Ok(Some(Addr::Re(self.regex(&src, icase)?)))
            }
            _ => Ok(None),
        }
    }
    fn text(&mut self) -> String {
        // `a text`, `a\` newline text (GNU one-line and POSIX forms).
        self.ws();
        if self.peek() == Some('\\') {
            self.i += 1;
            if self.peek() == Some('\n') {
                self.i += 1;
            }
        }
        let mut t = String::new();
        while let Some(c) = self.peek() {
            if c == '\n' {
                break;
            }
            if c == '\\' && self.c.get(self.i + 1) == Some(&'\n') {
                t.push('\n');
                self.i += 2;
                continue;
            }
            if c == '\\' {
                self.i += 1;
                if let Some(n) = self.peek() {
                    t.push(n);
                    self.i += 1;
                }
                continue;
            }
            t.push(c);
            self.i += 1;
        }
        t
    }
    fn parse(&mut self) -> Result<Vec<Cmd>, String> {
        let mut cmds: Vec<Cmd> = Vec::new();
        let mut opens: Vec<usize> = Vec::new();
        loop {
            while matches!(self.peek(), Some(' ') | Some('\t') | Some('\n') | Some(';')) {
                self.i += 1;
            }
            if self.peek().is_none() {
                break;
            }
            if self.peek() == Some('#') {
                while self.peek().is_some_and(|c| c != '\n') {
                    self.i += 1;
                }
                continue;
            }
            let a1 = self.addr()?;
            let mut a2 = None;
            if a1.is_some() && self.peek() == Some(',') {
                self.i += 1;
                if self.peek() == Some('+') {
                    self.i += 1;
                    a2 = Some(Addr::Plus(self.num().ok_or("expected number after +")?));
                } else {
                    a2 = Some(self.addr()?.ok_or("unexpected `,'")?);
                }
            }
            self.ws();
            let mut neg = false;
            while self.peek() == Some('!') {
                neg = true;
                self.i += 1;
                self.ws();
            }
            let c = self.peek().ok_or("missing command")?;
            self.i += 1;
            let kind = match c {
                's' => {
                    let d = self.peek().ok_or("unterminated `s' command")?;
                    self.i += 1;
                    let re_src = self.delimited(d, true)?;
                    let rep_src = self.delimited(d, false)?;
                    let (mut global, mut nth, mut print, mut icase) = (false, 1usize, false, false);
                    loop {
                        match self.peek() {
                            Some('g') => global = true,
                            Some('p') => print = true,
                            Some('i') | Some('I') => icase = true,
                            Some(c) if c.is_ascii_digit() => {
                                nth = self.num().unwrap_or(1).max(1);
                                continue;
                            }
                            Some('w') | Some('e') | Some('m') | Some('M') => {
                                return Err(format!("unsupported s flag {}", self.peek().unwrap()))
                            }
                            _ => break,
                        }
                        self.i += 1;
                    }
                    let re = self.regex(&re_src, icase)?;
                    Kind::Subst {
                        re,
                        repl: parse_repl(&rep_src),
                        global,
                        nth,
                        print,
                    }
                }
                'y' => {
                    let d = self.peek().ok_or("unterminated `y' command")?;
                    self.i += 1;
                    let a: Vec<char> = self
                        .delimited(d, true)?
                        .replace("\\\\", "\\")
                        .chars()
                        .collect();
                    let b: Vec<char> = self
                        .delimited(d, true)?
                        .replace("\\\\", "\\")
                        .chars()
                        .collect();
                    if a.len() != b.len() {
                        return Err("strings for `y' command are different lengths".into());
                    }
                    Kind::Trans(a, b)
                }
                'd' => Kind::Delete,
                'p' => Kind::Print,
                'q' => Kind::Quit(true),
                'Q' => Kind::Quit(false),
                'n' => Kind::Next,
                'N' => Kind::AppendNext,
                'a' => Kind::Append(self.text()),
                'i' => Kind::Insert(self.text()),
                'c' => Kind::Change(self.text()),
                '=' => Kind::LineNo,
                'h' | 'H' | 'g' | 'G' | 'x' => Kind::Hold(c),
                '{' => {
                    opens.push(cmds.len());
                    Kind::Open(0)
                }
                '}' => {
                    let o = opens.pop().ok_or("unexpected `}'")?;
                    let here = cmds.len();
                    if let Kind::Open(ref mut e) = cmds[o].kind {
                        *e = here;
                    }
                    Kind::Close
                }
                other => return Err(format!("unknown command: `{other}'")),
            };
            cmds.push(Cmd { a1, a2, neg, kind });
            if c == 'q' || c == 'Q' {
                self.ws();
                self.num();
            }
        }
        if !opens.is_empty() {
            return Err("unmatched `{'".into());
        }
        Ok(cmds)
    }
}

fn parse_repl(r: &str) -> Vec<Repl> {
    let c: Vec<char> = r.chars().collect();
    let mut v = Vec::new();
    let mut lit = String::new();
    let mut i = 0;
    while i < c.len() {
        match c[i] {
            '\\' if i + 1 < c.len() => {
                let n = c[i + 1];
                if n.is_ascii_digit() {
                    if !lit.is_empty() {
                        v.push(Repl::Lit(std::mem::take(&mut lit)));
                    }
                    v.push(Repl::Group(n.to_digit(10).unwrap() as usize));
                } else if n == 'n' {
                    lit.push('\n');
                } else if n == 't' {
                    lit.push('\t');
                } else {
                    lit.push(n);
                }
                i += 2;
            }
            '&' => {
                if !lit.is_empty() {
                    v.push(Repl::Lit(std::mem::take(&mut lit)));
                }
                v.push(Repl::Group(0));
                i += 1;
            }
            ch => {
                lit.push(ch);
                i += 1;
            }
        }
    }
    if !lit.is_empty() {
        v.push(Repl::Lit(lit));
    }
    v
}

struct Run<'a> {
    cmds: &'a [Cmd],
    active: Vec<bool>,
    end_line: Vec<usize>,
    last_re: Option<Regex>,
}

fn re_match(r: &Option<Regex>, last: &Option<Regex>, text: &str) -> Result<bool, RegexError> {
    match r.as_ref().or(last.as_ref()) {
        Some(r) => r.is_match(text),
        None => Ok(false),
    }
}

impl Run<'_> {
    fn hit1(&self, a: &Addr, n: usize, last: bool, ps: &str) -> Result<bool, RegexError> {
        Ok(match a {
            Addr::Line(l) => n == *l,
            Addr::Last => last,
            Addr::Re(r) => re_match(r, &self.last_re, ps)?,
            Addr::Plus(_) => false,
        })
    }
    fn selected(&mut self, k: usize, n: usize, last: bool, ps: &str) -> Result<bool, RegexError> {
        let c = &self.cmds[k];
        let r = match (&c.a1, &c.a2) {
            (None, _) => true,
            (Some(a), None) => self.hit1(a, n, last, ps)?,
            (Some(a), Some(b)) => {
                if self.active[k] {
                    let end = match b {
                        Addr::Line(l) => n >= *l,
                        Addr::Plus(_) => n >= self.end_line[k],
                        _ => self.hit1(b, n, last, ps)?,
                    };
                    if end {
                        self.active[k] = false;
                    }
                    true
                } else if self.hit1(a, n, last, ps)? {
                    match b {
                        Addr::Line(l) => self.active[k] = *l > n,
                        Addr::Plus(p) => {
                            self.end_line[k] = n + p;
                            self.active[k] = *p > 0;
                        }
                        _ => self.active[k] = !last,
                    }
                    true
                } else {
                    false
                }
            }
        };
        Ok(r != c.neg)
    }
}

fn substitute(
    ps: &str,
    re: &Regex,
    repl: &[Repl],
    global: bool,
    nth: usize,
) -> Result<Option<String>, RegexError> {
    let chars: Vec<char> = ps.chars().collect();
    let mut out = String::new();
    let mut pos = 0;
    let mut count = 0;
    let mut changed = false;
    while pos <= chars.len() {
        let m = match re.find_at(&chars, pos)? {
            Some(m) => m,
            None => break,
        };
        count += 1;
        out.extend(&chars[pos..m.start]);
        if count >= nth {
            for r in repl {
                match r {
                    Repl::Lit(l) => out.push_str(l),
                    Repl::Group(g) => {
                        if let Some(Some((a, b))) = m.groups.get(*g) {
                            out.extend(&chars[*a..*b]);
                        }
                    }
                }
            }
            changed = true;
        } else {
            out.extend(&chars[m.start..m.end]);
        }
        if m.end == m.start {
            if m.end < chars.len() {
                out.push(chars[m.end]);
            }
            pos = m.end + 1;
        } else {
            pos = m.end;
        }
        if changed && !global {
            break;
        }
    }
    if !changed {
        return Ok(None);
    }
    if pos < chars.len() {
        out.extend(&chars[pos..]);
    }
    Ok(Some(out))
}

/// Runs the script over the lines; returns the output and whether `q` was hit.
fn execute(
    cmds: &[Cmd],
    data: &[u8],
    quiet: bool,
    io: &Io,
    lineno: &mut usize,
) -> Result<(String, bool), String> {
    let ls: Vec<String> = lines(data).iter().map(|l| s(l)).collect();
    let mut out = String::new();
    let mut st = Run {
        cmds,
        active: vec![false; cmds.len()],
        end_line: vec![0; cmds.len()],
        last_re: None,
    };
    for c in cmds {
        if let Kind::Subst { re: Some(r), .. } = &c.kind {
            st.last_re = Some(r.clone());
        }
        if let Some(Addr::Re(Some(r))) = &c.a1 {
            st.last_re = Some(r.clone());
        }
    }
    let mut hold = String::new();
    let mut idx = 0;
    let too = |_: RegexError| "regular expression too complex".to_string();
    while idx < ls.len() {
        let mut ps = ls[idx].clone();
        idx += 1;
        *lineno += 1;
        let mut append_q: Vec<String> = Vec::new();
        let mut deleted = false;
        let mut quit = None;
        let mut k = 0;
        while k < cmds.len() {
            let last = idx == ls.len();
            let sel = st.selected(k, *lineno, last, &ps).map_err(too)?;
            let c = &cmds[k];
            if !sel {
                if let Kind::Open(end) = c.kind {
                    k = end + 1;
                    continue;
                }
                k += 1;
                continue;
            }
            match &c.kind {
                Kind::Subst {
                    re,
                    repl,
                    global,
                    nth,
                    print,
                } => {
                    let r = match re.as_ref().or(st.last_re.as_ref()) {
                        Some(r) => r.clone(),
                        None => return Err("no previous regular expression".into()),
                    };
                    if let Some(n) = substitute(&ps, &r, repl, *global, *nth).map_err(too)? {
                        ps = n;
                        if *print {
                            out.push_str(&ps);
                            out.push('\n');
                        }
                    }
                }
                Kind::Trans(a, b) => {
                    ps = ps
                        .chars()
                        .map(|ch| a.iter().position(|&x| x == ch).map(|i| b[i]).unwrap_or(ch))
                        .collect();
                }
                Kind::Delete => {
                    deleted = true;
                    break;
                }
                Kind::Print => {
                    out.push_str(&ps);
                    out.push('\n');
                }
                Kind::Quit(print) => {
                    quit = Some(*print);
                    break;
                }
                Kind::Next => {
                    if !quiet {
                        out.push_str(&ps);
                        out.push('\n');
                    }
                    if idx < ls.len() {
                        ps = ls[idx].clone();
                        idx += 1;
                        *lineno += 1;
                    } else {
                        deleted = true;
                        break;
                    }
                }
                Kind::AppendNext => {
                    if idx < ls.len() {
                        ps.push('\n');
                        ps.push_str(&ls[idx]);
                        idx += 1;
                        *lineno += 1;
                    } else {
                        break;
                    }
                }
                Kind::Append(t) => append_q.push(t.clone()),
                Kind::Insert(t) => {
                    out.push_str(t);
                    out.push('\n');
                }
                Kind::Change(t) => {
                    // With a range, the text replaces the whole range once, at its end.
                    if c.a2.is_none() || !st.active[k] {
                        out.push_str(t);
                        out.push('\n');
                    }
                    deleted = true;
                    break;
                }
                Kind::LineNo => out.push_str(&format!("{lineno}\n")),
                Kind::Hold(h) => match h {
                    'h' => hold = ps.clone(),
                    'H' => {
                        hold.push('\n');
                        hold.push_str(&ps);
                    }
                    'g' => ps = hold.clone(),
                    'G' => {
                        ps.push('\n');
                        ps.push_str(&hold);
                    }
                    _ => std::mem::swap(&mut ps, &mut hold),
                },
                Kind::Open(_) | Kind::Close => {}
            }
            k += 1;
        }
        if !deleted && (quit != Some(false)) && !quiet {
            out.push_str(&ps);
            out.push('\n');
        }
        for t in append_q {
            out.push_str(&t);
            out.push('\n');
        }
        if quit.is_some() {
            return Ok((out, true));
        }
    }
    let _ = io;
    Ok((out, false))
}

pub fn sed(sh: &mut Shell, a: &[String], io: &Io) -> i32 {
    let p = match opts(
        io,
        "sed",
        &a[1..],
        "ne:f:Erisu",
        &[
            ("quiet", 'n'),
            ("silent", 'n'),
            ("expression", 'e'),
            ("file", 'f'),
            ("regexp-extended", 'E'),
            ("in-place", 'i'),
            ("separate", 's'),
        ],
        false,
    ) {
        Some(p) => p,
        None => return 2,
    };
    let mut args = p.args.clone();
    let mut script = String::new();
    let mut have = false;
    for (f, v) in &p.flags {
        match f {
            'e' => {
                if have {
                    script.push('\n');
                }
                script.push_str(v.as_deref().unwrap_or(""));
                have = true;
            }
            'f' => {
                let file = v.as_deref().unwrap_or("");
                match read_file(sh, file) {
                    Ok(d) => {
                        if have {
                            script.push('\n');
                        }
                        script.push_str(&s(&d));
                        have = true;
                    }
                    Err(e) => {
                        io.eprint(&format!("sed: couldn't open file {file}: {e}\n"));
                        return 1;
                    }
                }
            }
            _ => {}
        }
    }
    if !have {
        if args.is_empty() {
            io.eprint("sed: no script given\n");
            return 1;
        }
        script = args.remove(0);
    }
    let mut last_re = None;
    let mut parser = P {
        c: script.chars().collect(),
        i: 0,
        ext: p.has('E') || p.has('r'),
        last_re: &mut last_re,
    };
    let cmds = match parser.parse() {
        Ok(c) => c,
        Err(e) => {
            io.eprint(&format!("sed: -e expression #1: {e}\n"));
            return 1;
        }
    };
    let quiet = p.has('n');
    if p.has('i') {
        if args.is_empty() {
            io.eprint("sed: no input files\n");
            return 1;
        }
        let mut st = 0;
        for f in &args {
            match read_file(sh, f) {
                Ok(d) => {
                    let mut n = 0;
                    match execute(&cmds, &d, quiet, io, &mut n) {
                        Ok((o, _)) => {
                            if let Err(e) = write_file(sh, f, o.as_bytes()) {
                                io.eprint(&format!("sed: {f}: {e}\n"));
                                st = 4;
                            }
                        }
                        Err(e) => {
                            io.eprint(&format!("sed: {e}\n"));
                            return 4;
                        }
                    }
                }
                Err(e) => {
                    io.eprint(&format!("sed: can't read {f}: {e}\n"));
                    st = 2;
                }
            }
        }
        return st;
    }
    let (ins, failed) = inputs(sh, io, "sed", &args);
    let data: Vec<u8> = {
        let mut v = Vec::new();
        for (_, d) in ins {
            v.extend_from_slice(&d);
            if !v.is_empty() && !v.ends_with(b"\n") {
                v.push(b'\n');
            }
        }
        v
    };
    let mut n = 0;
    match execute(&cmds, &data, quiet, io, &mut n) {
        Ok((o, _)) => io.print(&o),
        Err(e) => {
            io.eprint(&format!("sed: {e}\n"));
            return 4;
        }
    }
    if failed {
        2
    } else {
        0
    }
}
