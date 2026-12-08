//! The executor: shell state, expansion, redirections, pipelines and compound commands
//! (G1, SG-G1-1). Pipeline stages run one after another with buffered output (SG-AS-4).

use crate::ast::*;
use crate::parse::{is_name, parse_script, ParseError};
use crate::pattern;
use std::cell::RefCell;
use std::collections::HashMap;
use std::io::Write as _;
use std::path::PathBuf;
use std::rc::Rc;

/// SG-ERR-4: nesting bound for functions, `eval` and `source`.
pub const MAX_DEPTH: usize = 200;

pub struct Input {
    pub data: Vec<u8>,
    pub pos: usize,
}

pub struct Sink {
    pub data: Vec<u8>,
    /// 1 or 2 for the guest's real stdout/stderr (flushed after each command).
    pub real: Option<u8>,
    pub discard: bool,
}

pub type In = Rc<RefCell<Input>>;
pub type Out = Rc<RefCell<Sink>>;

pub fn input(data: Vec<u8>) -> In {
    Rc::new(RefCell::new(Input { data, pos: 0 }))
}

pub fn sink() -> Out {
    Rc::new(RefCell::new(Sink {
        data: Vec::new(),
        real: None,
        discard: false,
    }))
}

/// The three standard streams of a command.
#[derive(Clone)]
pub struct Io {
    pub stdin: In,
    pub out: Out,
    pub err: Out,
}

impl Io {
    /// The rest of standard input (consumes it).
    pub fn read_all(&self) -> Vec<u8> {
        let mut i = self.stdin.borrow_mut();
        let rest = i.data[i.pos..].to_vec();
        i.pos = i.data.len();
        rest
    }
    /// One line of standard input without its newline; `None` at end of input.
    pub fn read_line(&self) -> Option<Vec<u8>> {
        let mut i = self.stdin.borrow_mut();
        if i.pos >= i.data.len() {
            return None;
        }
        let start = i.pos;
        let end = i.data[start..]
            .iter()
            .position(|&b| b == b'\n')
            .map(|p| start + p);
        match end {
            Some(e) => {
                i.pos = e + 1;
                Some(i.data[start..e].to_vec())
            }
            None => {
                i.pos = i.data.len();
                Some(i.data[start..].to_vec())
            }
        }
    }
    pub fn write(&self, b: &[u8]) {
        let mut s = self.out.borrow_mut();
        if !s.discard {
            s.data.extend_from_slice(b);
        }
    }
    pub fn print(&self, s: &str) {
        self.write(s.as_bytes());
    }
    pub fn eprint(&self, s: &str) {
        let mut e = self.err.borrow_mut();
        if !e.discard {
            e.data.extend_from_slice(s.as_bytes());
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Flow {
    Break(u32),
    Continue(u32),
    Return(i32),
    Exit(i32),
}

pub type X = Result<i32, Flow>;

#[derive(Debug, Clone, Default)]
pub struct Var {
    pub value: String,
    pub exported: bool,
    pub readonly: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Opts {
    pub errexit: bool,
    pub nounset: bool,
    pub xtrace: bool,
    pub pipefail: bool,
}

/// A capability granted to this run, from the header line (SG-AS-8).
#[derive(Debug, Clone)]
pub struct Cap {
    pub name: String,
    pub host: String,
    pub kind: String,
}

#[derive(Clone)]
pub struct Shell {
    pub vars: HashMap<String, Var>,
    locals: Vec<Vec<(String, Option<Var>)>>,
    pub funcs: HashMap<String, Rc<Cmd>>,
    pub pos: Vec<String>,
    pub status: i32,
    pub cwd: String,
    pub opts: Opts,
    depth: usize,
    cond: usize,
    pub loops: usize,
    /// Count of command substitutions run (for the status of assignment-only commands).
    subs: u64,
    /// The host directory that stands for `/work`.
    pub work_root: PathBuf,
    pub caps: Vec<Cap>,
    pub io: Io,
    /// False in native unit tests: the real stdout/stderr buffers are kept for inspection.
    pub to_process: bool,
}

/// What a word becomes before field splitting.
enum Piece {
    Seg {
        text: String,
        quoted: bool,
        split: bool,
    },
    /// A field boundary from `"$@"`.
    Break,
}

struct Field {
    /// (text, glob-active)
    parts: Vec<(String, bool)>,
    keep: bool,
}

impl Field {
    fn new() -> Field {
        Field {
            parts: Vec::new(),
            keep: false,
        }
    }
    fn push(&mut self, s: &str, active: bool) {
        if s.is_empty() {
            return;
        }
        self.keep = true;
        if let Some(last) = self.parts.last_mut() {
            if last.1 == active {
                last.0.push_str(s);
                return;
            }
        }
        self.parts.push((s.to_string(), active));
    }
}

/// Lexically normalises an absolute path (removes `.`, `..` and repeated `/`).
pub fn normalise(path: &str) -> String {
    let mut out: Vec<&str> = Vec::new();
    for seg in path.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                out.pop();
            }
            s => out.push(s),
        }
    }
    format!("/{}", out.join("/"))
}

impl Shell {
    pub fn new(work_root: PathBuf, caps: Vec<Cap>) -> Shell {
        let out = Rc::new(RefCell::new(Sink {
            data: Vec::new(),
            real: Some(1),
            discard: false,
        }));
        let err = Rc::new(RefCell::new(Sink {
            data: Vec::new(),
            real: Some(2),
            discard: false,
        }));
        let mut sh = Shell {
            vars: HashMap::new(),
            locals: Vec::new(),
            funcs: HashMap::new(),
            pos: Vec::new(),
            status: 0,
            cwd: "/work".into(),
            opts: Opts::default(),
            depth: 0,
            cond: 0,
            loops: 0,
            subs: 0,
            work_root,
            caps,
            to_process: true,
            io: Io {
                stdin: input(Vec::new()),
                out,
                err,
            },
        };
        for (k, v) in [
            ("HOME", "/work"),
            ("PWD", "/work"),
            ("OLDPWD", "/work"),
            ("PATH", "/bin"),
            ("SHELL", "/bin/sh"),
            ("IFS", " \t\n"),
        ] {
            sh.vars.insert(
                k.into(),
                Var {
                    value: v.into(),
                    exported: k != "IFS",
                    readonly: false,
                },
            );
        }
        sh
    }

    /// Writes buffered output of the real stdout/stderr to the guest's streams.
    pub fn flush(&self) {
        if !self.to_process {
            return;
        }
        for s in [&self.io.out, &self.io.err] {
            let mut b = s.borrow_mut();
            if let Some(fd) = b.real {
                if !b.data.is_empty() {
                    if fd == 1 {
                        let _ = std::io::stdout().write_all(&b.data);
                    } else {
                        let _ = std::io::stderr().write_all(&b.data);
                    }
                    b.data.clear();
                }
            }
        }
    }

    /// Runs a whole script; returns the exit status.
    pub fn run_script(&mut self, src: &str) -> i32 {
        let code = match parse_script(src) {
            Ok(c) => match self.exec(&c) {
                Ok(s) => s,
                Err(Flow::Exit(n)) => n,
                Err(Flow::Return(n)) => n,
                Err(_) => self.status,
            },
            Err(e) => {
                self.io.eprint(&parse_error_text(&e));
                2
            }
        };
        let _ = std::io::stdout().flush();
        self.flush();
        code & 0xff
    }

    // ---- variables ----------------------------------------------------------------------

    pub fn get(&self, name: &str) -> Option<String> {
        self.vars.get(name).map(|v| v.value.clone())
    }

    pub fn set(&mut self, name: &str, value: &str) -> Result<(), String> {
        let e = self.vars.entry(name.to_string()).or_default();
        if e.readonly {
            return Err(format!("sh: {name}: readonly variable\n"));
        }
        e.value = value.to_string();
        Ok(())
    }

    pub fn set_or_report(&mut self, name: &str, value: &str) -> bool {
        match self.set(name, value) {
            Ok(()) => true,
            Err(m) => {
                self.io.eprint(&m);
                false
            }
        }
    }

    pub fn unset(&mut self, name: &str) -> Result<(), String> {
        if self.vars.get(name).is_some_and(|v| v.readonly) {
            return Err(format!(
                "sh: unset: {name}: cannot unset: readonly variable\n"
            ));
        }
        self.vars.remove(name);
        Ok(())
    }

    /// Declares `name` local to the running function.
    pub fn make_local(&mut self, name: &str) {
        let prev = self.vars.get(name).cloned();
        if let Some(frame) = self.locals.last_mut() {
            if !frame.iter().any(|(n, _)| n == name) {
                frame.push((name.to_string(), prev));
            }
        }
    }

    pub fn in_function(&self) -> bool {
        !self.locals.is_empty()
    }

    pub fn exported(&self) -> Vec<(String, String)> {
        let mut v: Vec<(String, String)> = self
            .vars
            .iter()
            .filter(|(_, v)| v.exported)
            .map(|(k, v)| (k.clone(), v.value.clone()))
            .collect();
        v.sort();
        v
    }

    fn special(&self, name: &str) -> Option<String> {
        match name {
            "?" => Some(self.status.to_string()),
            "#" => Some(self.pos.len().to_string()),
            "$" => Some("1".into()),
            "0" => Some("sh".into()),
            "@" | "*" => Some(self.pos.join(" ")),
            "-" => {
                let mut s = String::new();
                if self.opts.errexit {
                    s.push('e');
                }
                if self.opts.nounset {
                    s.push('u');
                }
                if self.opts.xtrace {
                    s.push('x');
                }
                Some(s)
            }
            n if n.chars().all(|c| c.is_ascii_digit()) => {
                let i: usize = n.parse().ok()?;
                self.pos.get(i.checked_sub(1)?).cloned()
            }
            _ => None,
        }
    }

    fn lookup(&self, name: &str) -> Option<String> {
        if name.chars().all(|c| c.is_ascii_digit())
            || matches!(name, "?" | "#" | "$" | "@" | "*" | "-")
        {
            self.special(name)
        } else {
            self.get(name)
        }
    }

    // ---- paths --------------------------------------------------------------------------

    /// The logical absolute form of `p` (relative to the working directory).
    pub fn resolve(&self, p: &str) -> String {
        if p.starts_with('/') {
            normalise(p)
        } else {
            normalise(&format!("{}/{}", self.cwd, p))
        }
    }

    /// The host path for a logical path. Inside the guest `/work` is the preopen itself;
    /// for native tests it maps to a temporary folder and everything else to a path that
    /// does not exist, as WASI refuses it in the guest (SG-G2-3).
    pub fn host(&self, logical: &str) -> PathBuf {
        let l = normalise(logical);
        if l == "/work" {
            return self.work_root.clone();
        }
        if let Some(rest) = l.strip_prefix("/work/") {
            return self.work_root.join(rest);
        }
        if cfg!(target_arch = "wasm32") {
            PathBuf::from(l)
        } else {
            self.work_root
                .join(".outside-work-is-not-available")
                .join(l.trim_start_matches('/'))
        }
    }

    /// The host path of a script-supplied path.
    pub fn path(&self, p: &str) -> PathBuf {
        self.host(&self.resolve(p))
    }

    /// `p` as written, for messages and for results relative to the working directory.
    pub fn display(&self, logical: &str) -> String {
        let base = if self.cwd == "/" {
            "/".to_string()
        } else {
            format!("{}/", self.cwd)
        };
        logical
            .strip_prefix(&base)
            .map(str::to_string)
            .unwrap_or_else(|| logical.to_string())
    }

    // ---- execution ----------------------------------------------------------------------

    pub fn exec(&mut self, c: &Cmd) -> X {
        let r = self.exec_inner(c);
        if let Ok(s) = r {
            self.status = s;
            let checks = matches!(
                c,
                Cmd::Simple { .. }
                    | Cmd::Subshell(_)
                    | Cmd::Cond(_)
                    | Cmd::Arith(_)
                    | Cmd::Pipeline { neg: false, .. }
            );
            if checks && s != 0 && self.opts.errexit && self.cond == 0 {
                return Err(Flow::Exit(s));
            }
        }
        r
    }

    fn in_cond(&mut self, c: &Cmd) -> X {
        self.cond += 1;
        let r = self.exec(c);
        self.cond -= 1;
        r
    }

    fn exec_inner(&mut self, c: &Cmd) -> X {
        match c {
            Cmd::List(items) => {
                let mut s = self.status;
                for it in items {
                    s = self.exec(it)?;
                }
                Ok(s)
            }
            Cmd::And(a, b) => {
                let s = self.in_cond(a)?;
                if s == 0 {
                    self.exec(b)
                } else {
                    Ok(s)
                }
            }
            Cmd::Or(a, b) => {
                let s = self.in_cond(a)?;
                if s != 0 {
                    self.exec(b)
                } else {
                    Ok(s)
                }
            }
            Cmd::Pipeline { neg, stages } => self.exec_pipeline(*neg, stages),
            Cmd::Simple {
                assigns,
                words,
                redirs,
                ..
            } => {
                let r = self.exec_simple(assigns, words, redirs);
                self.flush();
                r
            }
            Cmd::If { arms, els } => {
                for (cond, body) in arms {
                    if self.in_cond(cond)? == 0 {
                        return self.exec(body);
                    }
                }
                match els {
                    Some(e) => self.exec(e),
                    None => Ok(0),
                }
            }
            Cmd::Loop { until, cond, body } => {
                let mut last = 0;
                self.loops += 1;
                let r = loop {
                    let c = match self.in_cond(cond) {
                        Ok(c) => c,
                        Err(e) => break Err(e),
                    };
                    if (c == 0) == *until {
                        break Ok(last);
                    }
                    match self.exec(body) {
                        Ok(s) => last = s,
                        Err(Flow::Break(n)) => {
                            if n > 1 {
                                break Err(Flow::Break(n - 1));
                            }
                            break Ok(0);
                        }
                        Err(Flow::Continue(n)) => {
                            if n > 1 {
                                break Err(Flow::Continue(n - 1));
                            }
                        }
                        Err(e) => break Err(e),
                    }
                };
                self.loops -= 1;
                r
            }
            Cmd::For { var, words, body } => {
                let items = match words {
                    Some(ws) => {
                        let mut v = Vec::new();
                        for w in ws {
                            v.extend(self.expand(w)?);
                        }
                        v
                    }
                    None => self.pos.clone(),
                };
                let mut last = 0;
                self.loops += 1;
                let mut result = Ok(0);
                for it in items {
                    if !self.set_or_report(var, &it) {
                        result = Ok(1);
                        break;
                    }
                    match self.exec(body) {
                        Ok(s) => last = s,
                        Err(Flow::Break(n)) => {
                            result = if n > 1 {
                                Err(Flow::Break(n - 1))
                            } else {
                                Ok(0)
                            };
                            last = -1;
                            break;
                        }
                        Err(Flow::Continue(n)) => {
                            if n > 1 {
                                result = Err(Flow::Continue(n - 1));
                                last = -1;
                                break;
                            }
                        }
                        Err(e) => {
                            result = Err(e);
                            last = -1;
                            break;
                        }
                    }
                }
                self.loops -= 1;
                if last >= 0 {
                    Ok(last)
                } else {
                    result
                }
            }
            Cmd::Case { word, arms } => {
                let w = self.expand_single(word)?;
                for (pats, body) in arms {
                    for p in pats {
                        let pat = self.expand_pattern(p)?;
                        if pattern::matches(&pat, &w) {
                            return self.exec(body);
                        }
                    }
                }
                Ok(0)
            }
            Cmd::Group(b) => self.exec(b),
            Cmd::Subshell(b) => {
                let mut sub = self.clone();
                sub.loops = 0;
                Ok(match sub.exec(b) {
                    Ok(s) => s,
                    Err(Flow::Exit(n)) | Err(Flow::Return(n)) => n,
                    Err(_) => sub.status,
                })
            }
            Cmd::Func { name, body } => {
                self.funcs.insert(name.clone(), body.clone());
                Ok(0)
            }
            Cmd::Cond(toks) => {
                let mut i = 0;
                let v = self.cond_or(toks, &mut i)?;
                if i != toks.len() {
                    self.io
                        .eprint("sh: syntax error in conditional expression\n");
                    return Ok(2);
                }
                Ok(if v { 0 } else { 1 })
            }
            Cmd::Arith(w) => {
                let s = self.expand_single(w)?;
                let v = self.arith(&s)?;
                Ok(if v != 0 { 0 } else { 1 })
            }
            Cmd::Redirected(inner, redirs) => {
                let saved = self.io.clone();
                let pend = match self.setup_redirs(redirs) {
                    Ok(p) => p,
                    Err(m) => {
                        self.io.eprint(&m);
                        return Ok(1);
                    }
                };
                let r = self.exec(inner);
                self.finish_redirs(pend);
                self.io = saved;
                self.flush();
                r
            }
        }
    }

    fn exec_pipeline(&mut self, neg: bool, stages: &[Cmd]) -> X {
        if stages.len() == 1 {
            let s = self.in_cond(&stages[0])?;
            return Ok(if neg { (s == 0) as i32 } else { s });
        }
        let saved = self.io.clone();
        let mut data: Option<Vec<u8>> = None;
        let mut statuses = Vec::new();
        for (i, st) in stages.iter().enumerate() {
            let last = i + 1 == stages.len();
            let mut sub = self.clone();
            sub.loops = 0;
            sub.cond += 1;
            if let Some(d) = data.take() {
                sub.io.stdin = input(d);
            }
            let out = if last { saved.out.clone() } else { sink() };
            sub.io.out = out.clone();
            let s = match sub.exec(st) {
                Ok(s) => s,
                Err(Flow::Exit(n)) | Err(Flow::Return(n)) => n,
                Err(_) => sub.status,
            };
            statuses.push(s);
            if !last {
                data = Some(std::mem::take(&mut out.borrow_mut().data));
            }
            self.flush();
        }
        self.io = saved;
        let mut s = *statuses.last().unwrap_or(&0);
        if self.opts.pipefail {
            if let Some(f) = statuses.iter().rev().find(|&&x| x != 0) {
                s = *f;
            }
        }
        Ok(if neg { (s == 0) as i32 } else { s })
    }

    fn exec_simple(&mut self, assigns: &[(String, Word)], words: &[Word], redirs: &[Redir]) -> X {
        let mut fields = Vec::new();
        let subs_before = self.subs;
        for w in words {
            fields.extend(self.expand(w)?);
        }
        let mut values = Vec::new();
        for (name, w) in assigns {
            let v = self.expand_single(w)?;
            values.push((name.clone(), v));
        }
        let saved = self.io.clone();
        let pend = match self.setup_redirs(redirs) {
            Ok(p) => p,
            Err(m) => {
                self.io.eprint(&m);
                self.io = saved;
                return Ok(1);
            }
        };
        let r = if fields.is_empty() {
            // An assignment-only command has the status of its last command substitution.
            let mut s = if self.subs != subs_before {
                self.status
            } else {
                0
            };
            for (name, v) in values {
                if !self.assign(&name, &v) {
                    s = 1;
                }
            }
            Ok(s)
        } else {
            if self.opts.xtrace {
                let mut line = String::from("+");
                for (n, v) in &values {
                    line.push_str(&format!(" {n}={v}"));
                }
                for f in &fields {
                    line.push(' ');
                    line.push_str(f);
                }
                line.push('\n');
                self.io.eprint(&line);
            }
            self.run_command(&fields, values)
        };
        self.finish_redirs(pend);
        self.io = saved;
        r
    }

    fn assign(&mut self, name: &str, v: &str) -> bool {
        if let Some(base) = name.strip_suffix('+') {
            let cur = self.get(base).unwrap_or_default();
            return self.set_or_report(base, &format!("{cur}{v}"));
        }
        self.set_or_report(name, v)
    }

    /// Runs a command by name with already-expanded arguments.
    pub fn run_command(&mut self, fields: &[String], temp: Vec<(String, String)>) -> X {
        let name = fields[0].as_str();
        if let Some(body) = self.funcs.get(name).cloned() {
            let saved = self.push_temp(&temp, true);
            let r = self.call_function(&body, fields[1..].to_vec());
            self.pop_temp(saved);
            return r;
        }
        if let Some(b) = crate::builtins::lookup(name) {
            let special = crate::builtins::is_special(name);
            if special {
                for (n, v) in &temp {
                    self.assign(n, v);
                }
                let io = self.io.clone();
                return b(self, fields, &io);
            }
            let saved = self.push_temp(&temp, true);
            let io = self.io.clone();
            let r = b(self, fields, &io);
            self.pop_temp(saved);
            return r;
        }
        if let Some(t) = crate::tools::lookup(name) {
            let saved = self.push_temp(&temp, true);
            let io = self.io.clone();
            let r = t(self, fields, &io);
            self.pop_temp(saved);
            return Ok(r);
        }
        self.io.eprint(&format!("sh: {name}: command not found\n"));
        Ok(127)
    }

    fn push_temp(&mut self, temp: &[(String, String)], export: bool) -> Vec<(String, Option<Var>)> {
        let mut saved = Vec::new();
        for (n, v) in temp {
            let n = n.trim_end_matches('+').to_string();
            saved.push((n.clone(), self.vars.get(&n).cloned()));
            let e = self.vars.entry(n).or_default();
            e.value = v.clone();
            e.exported = export;
        }
        saved
    }

    fn pop_temp(&mut self, saved: Vec<(String, Option<Var>)>) {
        for (n, v) in saved.into_iter().rev() {
            match v {
                Some(v) => {
                    self.vars.insert(n, v);
                }
                None => {
                    self.vars.remove(&n);
                }
            }
        }
    }

    pub fn enter(&mut self) -> Result<(), Flow> {
        if self.depth >= MAX_DEPTH {
            self.io.eprint("sh: maximum nesting depth exceeded\n");
            return Err(Flow::Exit(2));
        }
        self.depth += 1;
        Ok(())
    }

    pub fn leave(&mut self) {
        self.depth -= 1;
    }

    pub fn call_function(&mut self, body: &Rc<Cmd>, args: Vec<String>) -> X {
        self.enter()?;
        let saved_pos = std::mem::replace(&mut self.pos, args);
        let saved_loops = std::mem::replace(&mut self.loops, 0);
        self.locals.push(Vec::new());
        let r = self.exec(body);
        if let Some(frame) = self.locals.pop() {
            for (n, v) in frame.into_iter().rev() {
                match v {
                    Some(v) => {
                        self.vars.insert(n, v);
                    }
                    None => {
                        self.vars.remove(&n);
                    }
                }
            }
        }
        self.pos = saved_pos;
        self.loops = saved_loops;
        self.leave();
        match r {
            Err(Flow::Return(n)) => Ok(n),
            other => other,
        }
    }

    /// Parses and runs `src` in this shell (`eval`, `source`).
    pub fn eval_source(&mut self, src: &str) -> X {
        let cmd = match parse_script(src) {
            Ok(c) => c,
            Err(e) => {
                self.io.eprint(&parse_error_text(&e));
                return Err(Flow::Exit(2));
            }
        };
        self.enter()?;
        let r = self.exec(&cmd);
        self.leave();
        r
    }

    /// Runs `c` with its standard output captured (command substitution).
    pub fn capture(&mut self, c: &Cmd) -> Result<String, Flow> {
        let mut sub = self.clone();
        sub.loops = 0;
        let out = sink();
        sub.io.out = out.clone();
        let s = match sub.exec(c) {
            Ok(s) => s,
            Err(Flow::Exit(n)) | Err(Flow::Return(n)) => n,
            Err(_) => sub.status,
        };
        sub.flush();
        self.status = s;
        self.subs += 1;
        let data = std::mem::take(&mut out.borrow_mut().data);
        let mut text = String::from_utf8_lossy(&data).into_owned();
        while text.ends_with('\n') {
            text.pop();
        }
        Ok(text)
    }

    pub fn arith(&mut self, s: &str) -> Result<i64, Flow> {
        struct E<'a>(&'a mut Shell, Option<String>);
        impl crate::arith::Env for E<'_> {
            fn get(&mut self, n: &str) -> String {
                if self.0.opts.nounset && self.0.lookup(n).is_none() && self.1.is_none() {
                    self.1 = Some(n.to_string());
                }
                self.0.lookup(n).unwrap_or_default()
            }
            fn set(&mut self, n: &str, v: i64) {
                let _ = self.0.set(n, &v.to_string());
            }
        }
        let mut e = E(self, None);
        let r = crate::arith::eval(s, &mut e);
        if let Some(n) = e.1 {
            self.io.eprint(&format!("sh: {n}: unbound variable\n"));
            return Err(Flow::Exit(1));
        }
        match r {
            Ok(v) => Ok(v),
            Err(m) => {
                self.io.eprint(&format!("sh: {m}\n"));
                Err(Flow::Exit(1))
            }
        }
    }

    // ---- redirections -------------------------------------------------------------------

    fn open_out(&self, target: &str, append: bool) -> Result<Option<(Out, PathBuf)>, String> {
        if target == "/dev/null" {
            let s = sink();
            s.borrow_mut().discard = true;
            return Ok(Some((s, PathBuf::new())));
        }
        if target == "/dev/stdout" || target == "/dev/stderr" {
            return Err(format!("sh: {target}: use >&1 or >&2 in the sandbox\n"));
        }
        let p = self.path(target);
        let r = if append {
            std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&p)
        } else {
            std::fs::File::create(&p)
        };
        match r {
            Ok(_) => Ok(Some((sink(), p))),
            Err(e) => Err(format!("sh: {target}: {}\n", io_reason(&e))),
        }
    }

    fn setup_redirs(&mut self, redirs: &[Redir]) -> Result<Vec<(Out, PathBuf)>, String> {
        let mut pend = Vec::new();
        for r in redirs {
            let target = match &r.op {
                RedirOp::Heredoc(_) => String::new(),
                _ => match self.expand_single(&r.target) {
                    Ok(t) => t,
                    Err(_) => return Err(String::new()),
                },
            };
            match &r.op {
                RedirOp::In => {
                    if target == "/dev/null" {
                        self.io.stdin = input(Vec::new());
                    } else {
                        match std::fs::read(self.path(&target)) {
                            Ok(d) => self.io.stdin = input(d),
                            Err(e) => return Err(format!("sh: {target}: {}\n", io_reason(&e))),
                        }
                    }
                }
                RedirOp::Out | RedirOp::Append | RedirOp::OutErr | RedirOp::AppendErr => {
                    let append = matches!(r.op, RedirOp::Append | RedirOp::AppendErr);
                    let (s, p) = self.open_out(&target, append)?.unwrap();
                    if !p.as_os_str().is_empty() {
                        pend.push((s.clone(), p));
                    }
                    match r.op {
                        RedirOp::OutErr | RedirOp::AppendErr => {
                            self.io.out = s.clone();
                            self.io.err = s;
                        }
                        _ => {
                            if r.fd == 2 {
                                self.io.err = s;
                            } else {
                                self.io.out = s;
                            }
                        }
                    }
                }
                RedirOp::DupOut => match target.as_str() {
                    "1" => {
                        if r.fd == 2 {
                            self.io.err = self.io.out.clone();
                        }
                    }
                    "2" => {
                        if r.fd == 1 {
                            self.io.out = self.io.err.clone();
                        }
                    }
                    "-" => {
                        let s = sink();
                        s.borrow_mut().discard = true;
                        if r.fd == 2 {
                            self.io.err = s;
                        } else {
                            self.io.out = s;
                        }
                    }
                    other if r.fd == 1 && other.parse::<i32>().is_err() => {
                        let (s, p) = self.open_out(other, false)?.unwrap();
                        if !p.as_os_str().is_empty() {
                            pend.push((s.clone(), p));
                        }
                        self.io.out = s.clone();
                        self.io.err = s;
                    }
                    _ => {
                        return Err(
                            "sh: unsupported feature: redirection to file descriptor N\n".into(),
                        )
                    }
                },
                RedirOp::DupIn => {
                    if target != "0" && target != "-" {
                        return Err(
                            "sh: unsupported feature: redirection to file descriptor N\n".into(),
                        );
                    }
                }
                RedirOp::Heredoc(body) => {
                    let w = body.borrow().clone();
                    let text = self.expand_single(&w).map_err(|_| String::new())?;
                    self.io.stdin = input(text.into_bytes());
                }
                RedirOp::HereString => {
                    self.io.stdin = input(format!("{target}\n").into_bytes());
                }
            }
        }
        Ok(pend)
    }

    fn finish_redirs(&mut self, pend: Vec<(Out, PathBuf)>) {
        for (s, p) in pend {
            let data = std::mem::take(&mut s.borrow_mut().data);
            if data.is_empty() {
                continue;
            }
            let r = std::fs::OpenOptions::new()
                .append(true)
                .open(&p)
                .and_then(|mut f| f.write_all(&data));
            if let Err(e) = r {
                self.io
                    .eprint(&format!("sh: write error: {}\n", io_reason(&e)));
            }
        }
    }

    // ---- expansion ----------------------------------------------------------------------

    fn pieces(&mut self, w: &Word, out: &mut Vec<Piece>) -> Result<(), Flow> {
        for p in w {
            match p {
                Part::Lit(s) => out.push(Piece::Seg {
                    text: s.clone(),
                    quoted: false,
                    split: false,
                }),
                Part::Quoted(s) => out.push(Piece::Seg {
                    text: s.clone(),
                    quoted: true,
                    split: false,
                }),
                Part::Tilde => out.push(Piece::Seg {
                    text: self.get("HOME").unwrap_or_else(|| "/work".into()),
                    quoted: true,
                    split: false,
                }),
                Part::Param(param, q) => {
                    if matches!(param.op, ParamOp::Plain)
                        && (param.name == "@" || (param.name == "*" && !q))
                    {
                        for (i, a) in self.pos.clone().iter().enumerate() {
                            if i > 0 {
                                if *q {
                                    out.push(Piece::Break);
                                } else {
                                    out.push(Piece::Seg {
                                        text: " ".into(),
                                        quoted: false,
                                        split: true,
                                    });
                                }
                            }
                            out.push(Piece::Seg {
                                text: a.clone(),
                                quoted: *q,
                                split: !q,
                            });
                        }
                        continue;
                    }
                    if matches!(param.op, ParamOp::Plain) && param.name == "*" && *q {
                        let sep = self
                            .get("IFS")
                            .map(|s| s.chars().next().map(|c| c.to_string()).unwrap_or_default())
                            .unwrap_or_else(|| " ".into());
                        out.push(Piece::Seg {
                            text: self.pos.join(&sep),
                            quoted: true,
                            split: false,
                        });
                        continue;
                    }
                    let v = self.param(param)?;
                    out.push(Piece::Seg {
                        text: v,
                        quoted: *q,
                        split: !q,
                    });
                }
                Part::CmdSub(c, q) => {
                    let v = self.capture(c)?;
                    out.push(Piece::Seg {
                        text: v,
                        quoted: *q,
                        split: !q,
                    });
                }
                Part::Arith(inner, q) => {
                    let s = self.expand_single(inner)?;
                    let v = self.arith(&s)?;
                    out.push(Piece::Seg {
                        text: v.to_string(),
                        quoted: *q,
                        split: !q,
                    });
                }
            }
        }
        Ok(())
    }

    /// Full expansion: parameters, substitutions, field splitting and pathname expansion.
    pub fn expand(&mut self, w: &Word) -> Result<Vec<String>, Flow> {
        let mut pieces = Vec::new();
        self.pieces(w, &mut pieces)?;
        let ifs = self.get("IFS").unwrap_or_else(|| " \t\n".into());
        let mut fields: Vec<Field> = Vec::new();
        let mut cur = Field::new();
        for p in pieces {
            match p {
                Piece::Break => {
                    cur.keep = true;
                    fields.push(std::mem::replace(&mut cur, Field::new()));
                }
                Piece::Seg {
                    text,
                    quoted,
                    split,
                } => {
                    if quoted {
                        cur.keep = true;
                        cur.push(&text, false);
                    } else if split && !ifs.is_empty() {
                        let mut buf = String::new();
                        for ch in text.chars() {
                            if ifs.contains(ch) {
                                cur.push(&buf, true);
                                buf.clear();
                                let ws = ch == ' ' || ch == '\t' || ch == '\n';
                                if cur.keep || !ws {
                                    if !ws {
                                        cur.keep = true;
                                    }
                                    fields.push(std::mem::replace(&mut cur, Field::new()));
                                }
                            } else {
                                buf.push(ch);
                            }
                        }
                        cur.push(&buf, true);
                    } else {
                        cur.push(&text, true);
                    }
                }
            }
        }
        if cur.keep {
            fields.push(cur);
        }
        let mut out = Vec::new();
        for f in fields {
            let active = f.parts.iter().any(|(t, a)| *a && pattern::has_glob(t));
            let plain: String = f.parts.iter().map(|(t, _)| t.as_str()).collect();
            if active {
                let pat: String = f
                    .parts
                    .iter()
                    .map(|(t, a)| if *a { t.clone() } else { pattern::escape(t) })
                    .collect();
                let m = self.glob(&pat);
                if m.is_empty() {
                    out.push(plain);
                } else {
                    out.extend(m);
                }
            } else {
                out.push(plain);
            }
        }
        Ok(out)
    }

    /// Expansion to one string: no splitting, no pathname expansion.
    pub fn expand_single(&mut self, w: &Word) -> Result<String, Flow> {
        let mut pieces = Vec::new();
        self.pieces(w, &mut pieces)?;
        let mut s = String::new();
        for p in pieces {
            match p {
                Piece::Break => s.push(' '),
                Piece::Seg { text, .. } => s.push_str(&text),
            }
        }
        Ok(s)
    }

    /// Expansion to a pattern: quoted text is escaped so it matches literally.
    pub fn expand_pattern(&mut self, w: &Word) -> Result<String, Flow> {
        let mut pieces = Vec::new();
        self.pieces(w, &mut pieces)?;
        let mut s = String::new();
        for p in pieces {
            match p {
                Piece::Break => s.push(' '),
                Piece::Seg { text, quoted, .. } => {
                    if quoted {
                        s.push_str(&pattern::escape(&text));
                    } else {
                        s.push_str(&text);
                    }
                }
            }
        }
        Ok(s)
    }

    fn param(&mut self, p: &Param) -> Result<String, Flow> {
        let name = p.name.as_str();
        let val = self.lookup(name);
        let set = val.is_some();
        let v = val.clone().unwrap_or_default();
        let unbound = |sh: &mut Shell| -> Result<String, Flow> {
            sh.io.eprint(&format!("sh: {name}: unbound variable\n"));
            Err(Flow::Exit(1))
        };
        Ok(match &p.op {
            ParamOp::Plain => {
                if !set && self.opts.nounset && !matches!(name, "@" | "*") {
                    return unbound(self);
                }
                v
            }
            ParamOp::Len => {
                if !set && self.opts.nounset {
                    return unbound(self);
                }
                v.chars().count().to_string()
            }
            ParamOp::Default { colon, w } => {
                if !set || (*colon && v.is_empty()) {
                    self.expand_single(w)?
                } else {
                    v
                }
            }
            ParamOp::Assign { colon, w } => {
                if !set || (*colon && v.is_empty()) {
                    let nv = self.expand_single(w)?;
                    if !is_name(name) {
                        self.io
                            .eprint(&format!("sh: ${name}: cannot assign in this way\n"));
                        return Err(Flow::Exit(1));
                    }
                    if let Err(m) = self.set(name, &nv) {
                        self.io.eprint(&m);
                        return Err(Flow::Exit(1));
                    }
                    nv
                } else {
                    v
                }
            }
            ParamOp::Alt { colon, w } => {
                if set && !(*colon && v.is_empty()) {
                    self.expand_single(w)?
                } else {
                    String::new()
                }
            }
            ParamOp::Error { colon, w } => {
                if !set || (*colon && v.is_empty()) {
                    let msg = self.expand_single(w)?;
                    let msg = if msg.is_empty() {
                        "parameter null or not set".to_string()
                    } else {
                        msg
                    };
                    self.io.eprint(&format!("sh: {name}: {msg}\n"));
                    return Err(Flow::Exit(1));
                }
                v
            }
            ParamOp::TrimPrefix { longest, pat } => {
                if !set && self.opts.nounset {
                    return unbound(self);
                }
                let pat = self.expand_pattern(pat)?;
                let chars: Vec<char> = v.chars().collect();
                let mut cut = None;
                let range: Vec<usize> = if *longest {
                    (0..=chars.len()).rev().collect()
                } else {
                    (0..=chars.len()).collect()
                };
                for i in range {
                    let pre: String = chars[..i].iter().collect();
                    if pattern::matches(&pat, &pre) {
                        cut = Some(i);
                        break;
                    }
                }
                match cut {
                    Some(i) => chars[i..].iter().collect(),
                    None => v,
                }
            }
            ParamOp::TrimSuffix { longest, pat } => {
                if !set && self.opts.nounset {
                    return unbound(self);
                }
                let pat = self.expand_pattern(pat)?;
                let chars: Vec<char> = v.chars().collect();
                let mut cut = None;
                let range: Vec<usize> = if *longest {
                    (0..=chars.len()).collect()
                } else {
                    (0..=chars.len()).rev().collect()
                };
                for i in range {
                    let suf: String = chars[i..].iter().collect();
                    if pattern::matches(&pat, &suf) {
                        cut = Some(i);
                        break;
                    }
                }
                match cut {
                    Some(i) => chars[..i].iter().collect(),
                    None => v,
                }
            }
            ParamOp::Replace {
                all,
                anchor,
                pat,
                rep,
            } => {
                if !set && self.opts.nounset {
                    return unbound(self);
                }
                let pat = self.expand_pattern(pat)?;
                let rep = self.expand_single(rep)?;
                replace(&v, &pat, &rep, *all, *anchor)
            }
            ParamOp::Substr { off, len } => {
                if !set && self.opts.nounset {
                    return unbound(self);
                }
                let o = self.expand_single(off)?;
                let o = self.arith(&o)?;
                let chars: Vec<char> = v.chars().collect();
                let n = chars.len() as i64;
                let start = if o < 0 { (n + o).max(0) } else { o.min(n) };
                let end = match len {
                    Some(l) => {
                        let l = self.expand_single(l)?;
                        let l = self.arith(&l)?;
                        if l < 0 {
                            (n + l).max(start)
                        } else {
                            (start + l).min(n)
                        }
                    }
                    None => n,
                };
                chars[start as usize..end.max(start) as usize]
                    .iter()
                    .collect()
            }
            ParamOp::Upper { all } => {
                if *all {
                    v.to_uppercase()
                } else {
                    let mut c = v.chars();
                    match c.next() {
                        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
                        None => v,
                    }
                }
            }
            ParamOp::Lower { all } => {
                if *all {
                    v.to_lowercase()
                } else {
                    let mut c = v.chars();
                    match c.next() {
                        Some(f) => f.to_lowercase().collect::<String>() + c.as_str(),
                        None => v,
                    }
                }
            }
        })
    }

    /// Pathname expansion of `pat` (escaped pattern). Returns sorted matches, or none.
    pub fn glob(&self, pat: &str) -> Vec<String> {
        let absolute = pat.starts_with('/');
        let comps: Vec<&str> = pat.split('/').filter(|c| !c.is_empty()).collect();
        // Each candidate: (logical absolute path, display path).
        let mut cands: Vec<(String, String)> = vec![if absolute {
            ("/".to_string(), "/".to_string())
        } else {
            (self.cwd.clone(), String::new())
        }];
        for (i, comp) in comps.iter().enumerate() {
            let last = i + 1 == comps.len();
            let mut next = Vec::new();
            for (logical, shown) in &cands {
                let join = |base: &str, name: &str| {
                    if base.is_empty() {
                        name.to_string()
                    } else if base.ends_with('/') {
                        format!("{base}{name}")
                    } else {
                        format!("{base}/{name}")
                    }
                };
                if pattern::has_glob(comp) {
                    let rd = match std::fs::read_dir(self.host(logical)) {
                        Ok(r) => r,
                        Err(_) => continue,
                    };
                    let mut names: Vec<String> = rd
                        .filter_map(|e| e.ok())
                        .filter_map(|e| e.file_name().into_string().ok())
                        .filter(|n| pattern::matches_path(comp, n))
                        .collect();
                    names.sort();
                    for n in names {
                        let l = join(logical, &n);
                        if !last && !self.host(&l).is_dir() {
                            continue;
                        }
                        next.push((l, join(shown, &n)));
                    }
                } else {
                    let n = pattern::unescape(comp);
                    let l = join(logical, &n);
                    if last && !self.host(&l).exists() {
                        continue;
                    }
                    next.push((l, join(shown, &n)));
                }
            }
            cands = next;
            if cands.is_empty() {
                return Vec::new();
            }
        }
        let mut out: Vec<String> = cands.into_iter().map(|(_, s)| s).collect();
        if pat.ends_with('/') {
            out = out.into_iter().map(|s| format!("{s}/")).collect();
        }
        out
    }

    // ---- [[ … ]] --------------------------------------------------------------------------

    fn cond_or(&mut self, t: &[CondTok], i: &mut usize) -> Result<bool, Flow> {
        let mut v = self.cond_and(t, i)?;
        while matches!(t.get(*i), Some(CondTok::Op(o)) if o == "||") {
            *i += 1;
            let r = self.cond_and(t, i)?;
            v = v || r;
        }
        Ok(v)
    }

    fn cond_and(&mut self, t: &[CondTok], i: &mut usize) -> Result<bool, Flow> {
        let mut v = self.cond_not(t, i)?;
        while matches!(t.get(*i), Some(CondTok::Op(o)) if o == "&&") {
            *i += 1;
            let r = self.cond_not(t, i)?;
            v = v && r;
        }
        Ok(v)
    }

    fn cond_not(&mut self, t: &[CondTok], i: &mut usize) -> Result<bool, Flow> {
        if matches!(t.get(*i), Some(CondTok::Op(o)) if o == "!") {
            *i += 1;
            return Ok(!self.cond_not(t, i)?);
        }
        self.cond_primary(t, i)
    }

    fn cond_primary(&mut self, t: &[CondTok], i: &mut usize) -> Result<bool, Flow> {
        if matches!(t.get(*i), Some(CondTok::Op(o)) if o == "(") {
            *i += 1;
            let v = self.cond_or(t, i)?;
            if matches!(t.get(*i), Some(CondTok::Op(o)) if o == ")") {
                *i += 1;
            }
            return Ok(v);
        }
        let first = match t.get(*i) {
            Some(CondTok::Word(w)) => w.clone(),
            _ => {
                self.io
                    .eprint("sh: syntax error in conditional expression\n");
                return Err(Flow::Exit(2));
            }
        };
        let raw = crate::parse::word_text(&first);
        // Unary file and string operators.
        let unary = raw.len() == 2 && raw.starts_with('-') && crate::builtins::is_unary(&raw);
        if unary && first.iter().all(|p| matches!(p, Part::Lit(_))) {
            if let Some(CondTok::Word(arg)) = t.get(*i + 1) {
                let next_is_binop = matches!(
                    t.get(*i + 2),
                    Some(CondTok::Word(_)) | Some(CondTok::Op(_))
                ) && matches!(t.get(*i + 1), Some(CondTok::Word(w)) if crate::builtins::is_binary(&crate::parse::word_text(w)));
                if !next_is_binop {
                    let a = self.expand_single(arg)?;
                    *i += 2;
                    return Ok(crate::builtins::unary_test(self, &raw, &a));
                }
            }
        }
        let left = self.expand_single(&first)?;
        *i += 1;
        let op = match t.get(*i) {
            Some(CondTok::Word(w)) => crate::parse::word_text(w),
            Some(CondTok::Op(o)) if o == "<" || o == ">" => o.clone(),
            _ => return Ok(!left.is_empty()),
        };
        match op.as_str() {
            "==" | "=" | "!=" => {
                *i += 1;
                let rhs = match t.get(*i) {
                    Some(CondTok::Word(w)) => w.clone(),
                    _ => return Err(self.cond_err()),
                };
                *i += 1;
                let pat = self.expand_pattern(&rhs)?;
                let m = pattern::matches(&pat, &left);
                Ok(if op == "!=" { !m } else { m })
            }
            "=~" => {
                *i += 1;
                let rhs = match t.get(*i) {
                    Some(CondTok::Regex(w)) => w.clone(),
                    _ => return Err(self.cond_err()),
                };
                *i += 1;
                let mut re = String::new();
                let mut pieces = Vec::new();
                self.pieces(&rhs, &mut pieces)?;
                for p in pieces {
                    if let Piece::Seg { text, quoted, .. } = p {
                        if quoted {
                            for c in text.chars() {
                                if "\\.[]()*+?{}|^$".contains(c) {
                                    re.push('\\');
                                }
                                re.push(c);
                            }
                        } else {
                            re.push_str(&text);
                        }
                    }
                }
                match crate::regex::Regex::new(&re, true, false) {
                    Ok(r) => match r.is_match(&left) {
                        Ok(b) => Ok(b),
                        Err(_) => {
                            self.io.eprint("sh: regular expression too complex\n");
                            Err(Flow::Exit(2))
                        }
                    },
                    Err(_) => {
                        self.io
                            .eprint(&format!("sh: invalid regular expression: {re}\n"));
                        Ok(false)
                    }
                }
            }
            "<" | ">" => {
                *i += 1;
                let rhs = match t.get(*i) {
                    Some(CondTok::Word(w)) => w.clone(),
                    _ => return Err(self.cond_err()),
                };
                *i += 1;
                let r = self.expand_single(&rhs)?;
                Ok(if op == "<" { left < r } else { left > r })
            }
            o if crate::builtins::is_binary(o) => {
                *i += 1;
                let rhs = match t.get(*i) {
                    Some(CondTok::Word(w)) => w.clone(),
                    _ => return Err(self.cond_err()),
                };
                *i += 1;
                let r = self.expand_single(&rhs)?;
                if matches!(o, "-eq" | "-ne" | "-lt" | "-le" | "-gt" | "-ge") {
                    let a = self.arith(&left)?;
                    let b = self.arith(&r)?;
                    return Ok(match o {
                        "-eq" => a == b,
                        "-ne" => a != b,
                        "-lt" => a < b,
                        "-le" => a <= b,
                        "-gt" => a > b,
                        _ => a >= b,
                    });
                }
                Ok(crate::builtins::binary_test(self, &left, o, &r).unwrap_or(false))
            }
            "&&" | "||" | ")" => Ok(!left.is_empty()),
            other => {
                self.io.eprint(&format!(
                    "sh: unsupported feature: [[ operator {other} ]]\n"
                ));
                Err(Flow::Exit(2))
            }
        }
    }

    fn cond_err(&mut self) -> Flow {
        self.io
            .eprint("sh: syntax error in conditional expression\n");
        Flow::Exit(2)
    }
}

fn replace(v: &str, pat: &str, rep: &str, all: bool, anchor: Option<char>) -> String {
    let chars: Vec<char> = v.chars().collect();
    let n = chars.len();
    let sub = |a: usize, b: usize| chars[a..b].iter().collect::<String>();
    match anchor {
        Some('#') => {
            for e in (0..=n).rev() {
                if pattern::matches(pat, &sub(0, e)) {
                    return format!("{rep}{}", sub(e, n));
                }
            }
            v.to_string()
        }
        Some(_) => {
            for s in 0..=n {
                if pattern::matches(pat, &sub(s, n)) {
                    return format!("{}{rep}", sub(0, s));
                }
            }
            v.to_string()
        }
        None => {
            let mut out = String::new();
            let mut i = 0;
            let mut done = false;
            while i < n {
                if !done {
                    let mut found = None;
                    for e in (i + 1..=n).rev() {
                        if pattern::matches(pat, &sub(i, e)) {
                            found = Some(e);
                            break;
                        }
                    }
                    if let Some(e) = found {
                        out.push_str(rep);
                        i = e;
                        if !all {
                            done = true;
                        }
                        continue;
                    }
                }
                out.push(chars[i]);
                i += 1;
            }
            out
        }
    }
}

pub fn parse_error_text(e: &ParseError) -> String {
    match e {
        ParseError::Unsupported(f) => format!("sh: unsupported feature: {f}\n"),
        ParseError::Syntax(w, l) => format!("sh: syntax error: {w} (line {l})\n"),
    }
}

/// The message for an I/O error, without the OS error number.
pub fn io_reason(e: &std::io::Error) -> String {
    use std::io::ErrorKind::*;
    match e.kind() {
        NotFound => "No such file or directory".into(),
        PermissionDenied => "Permission denied".into(),
        AlreadyExists => "File exists".into(),
        _ => {
            let s = e.to_string();
            match s.find(" (os error") {
                Some(i) => s[..i].to_string(),
                None => s,
            }
        }
    }
}
