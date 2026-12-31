//! `awk` (SG-G2-2): a tree-walking interpreter of the POSIX awk language — patterns,
//! `BEGIN`/`END`, ranges, fields, associative arrays, user functions, `getline var <file`,
//! `print`/`printf` to files under `/work`. `system` and command pipes are refused (SG-ERR-1).

use super::{read_file, s};
use crate::exec::{Io, Shell};
use crate::regex::Regex;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

// ---- lexer ----------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
enum T {
    Num(f64),
    Str(String),
    Re(String),
    Name(String),
    FuncName(String),
    Builtin(String),
    Kw(&'static str),
    Op(&'static str),
    Nl,
    Eof,
}

const KWS: &[&str] = &[
    "BEGIN", "END", "function", "func", "if", "else", "while", "for", "do", "break", "continue",
    "next", "nextfile", "exit", "return", "delete", "in", "getline", "print", "printf",
];
const BUILTINS: &[&str] = &[
    "length", "substr", "index", "split", "sub", "gsub", "match", "sprintf", "tolower", "toupper",
    "int", "sqrt", "exp", "log", "sin", "cos", "atan2", "rand", "srand", "system", "close",
    "fflush",
];
const OPS: &[&str] = &[
    "+=", "-=", "*=", "/=", "%=", "^=", "**=", "==", "<=", ">=", "!=", "++", "--", "&&", "||",
    ">>", "!~", "**", "{", "}", "(", ")", "[", "]", ";", ",", "+", "-", "*", "/", "%", "^", "!",
    ">", "<", "|", "?", ":", "~", "$", "=",
];

fn lex(src: &str) -> Result<Vec<T>, String> {
    let c: Vec<char> = src.chars().collect();
    let mut i = 0;
    let mut out: Vec<T> = Vec::new();
    let operand_before = |out: &Vec<T>| {
        matches!(
            out.last(),
            Some(T::Num(_))
                | Some(T::Str(_))
                | Some(T::Name(_))
                | Some(T::Builtin(_))
                | Some(T::Op(")"))
                | Some(T::Op("]"))
                | Some(T::Op("$"))
                | Some(T::Op("++"))
                | Some(T::Op("--"))
        )
    };
    while i < c.len() {
        let ch = c[i];
        if ch == ' ' || ch == '\t' || ch == '\r' {
            i += 1;
            continue;
        }
        if ch == '\\' && c.get(i + 1) == Some(&'\n') {
            i += 2;
            continue;
        }
        if ch == '#' {
            while i < c.len() && c[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if ch == '\n' {
            out.push(T::Nl);
            i += 1;
            continue;
        }
        if ch == '"' {
            i += 1;
            let mut s = String::new();
            loop {
                let x = *c.get(i).ok_or("unterminated string")?;
                i += 1;
                match x {
                    '"' => break,
                    '\\' => {
                        let e = *c.get(i).ok_or("unterminated string")?;
                        i += 1;
                        match e {
                            'n' => s.push('\n'),
                            't' => s.push('\t'),
                            'r' => s.push('\r'),
                            '\\' => s.push('\\'),
                            '"' => s.push('"'),
                            '/' => s.push('/'),
                            'a' => s.push('\x07'),
                            'b' => s.push('\x08'),
                            'f' => s.push('\x0c'),
                            'v' => s.push('\x0b'),
                            '\n' => {}
                            d if d.is_digit(8) => {
                                let mut v = d.to_digit(8).unwrap();
                                let mut k = 0;
                                while k < 2 && c.get(i).is_some_and(|x| x.is_digit(8)) {
                                    v = v * 8 + c[i].to_digit(8).unwrap();
                                    i += 1;
                                    k += 1;
                                }
                                s.push(char::from_u32(v).unwrap_or('?'));
                            }
                            other => {
                                s.push('\\');
                                s.push(other);
                            }
                        }
                    }
                    x => s.push(x),
                }
            }
            out.push(T::Str(s));
            continue;
        }
        if ch == '/' && !operand_before(&out) {
            i += 1;
            let mut s = String::new();
            let mut in_class = false;
            loop {
                let x = *c.get(i).ok_or("unterminated regular expression")?;
                i += 1;
                if x == '\n' {
                    return Err("newline in regular expression".into());
                }
                if x == '\\' {
                    let e = *c.get(i).ok_or("unterminated regular expression")?;
                    i += 1;
                    if e == '/' {
                        s.push('/');
                    } else {
                        s.push('\\');
                        s.push(e);
                    }
                    continue;
                }
                if x == '[' {
                    in_class = true;
                } else if x == ']' {
                    in_class = false;
                } else if x == '/' && !in_class {
                    break;
                }
                s.push(x);
            }
            out.push(T::Re(s));
            continue;
        }
        if ch.is_ascii_digit() || (ch == '.' && c.get(i + 1).is_some_and(|d| d.is_ascii_digit())) {
            let st = i;
            if ch == '0' && matches!(c.get(i + 1), Some('x') | Some('X')) {
                i += 2;
                while i < c.len() && c[i].is_ascii_hexdigit() {
                    i += 1;
                }
                let h: String = c[st + 2..i].iter().collect();
                out.push(T::Num(i64::from_str_radix(&h, 16).unwrap_or(0) as f64));
                continue;
            }
            while i < c.len() && (c[i].is_ascii_digit() || c[i] == '.') {
                i += 1;
            }
            if i < c.len() && (c[i] == 'e' || c[i] == 'E') {
                let save = i;
                i += 1;
                if i < c.len() && (c[i] == '+' || c[i] == '-') {
                    i += 1;
                }
                if i < c.len() && c[i].is_ascii_digit() {
                    while i < c.len() && c[i].is_ascii_digit() {
                        i += 1;
                    }
                } else {
                    i = save;
                }
            }
            let t: String = c[st..i].iter().collect();
            out.push(T::Num(t.parse().map_err(|_| format!("bad number {t}"))?));
            continue;
        }
        if ch.is_alphabetic() || ch == '_' {
            let st = i;
            while i < c.len() && (c[i].is_alphanumeric() || c[i] == '_') {
                i += 1;
            }
            let w: String = c[st..i].iter().collect();
            if let Some(k) = KWS.iter().find(|k| **k == w) {
                out.push(T::Kw(k));
            } else if BUILTINS.contains(&w.as_str()) {
                out.push(T::Builtin(w));
            } else if c.get(i) == Some(&'(') {
                out.push(T::FuncName(w));
            } else {
                out.push(T::Name(w));
            }
            continue;
        }
        let mut found = None;
        for op in OPS {
            if c[i..].iter().take(op.len()).copied().eq(op.chars()) {
                found = Some(*op);
                break;
            }
        }
        match found {
            Some(op) => {
                i += op.len();
                out.push(T::Op(op));
            }
            None => return Err(format!("syntax error at `{ch}'")),
        }
    }
    out.push(T::Eof);
    Ok(out)
}

// ---- syntax tree -----------------------------------------------------------------------

#[derive(Debug, Clone)]
enum E {
    Num(f64),
    Str(String),
    Re(String),
    Var(String),
    Field(Box<E>),
    Index(String, Vec<E>),
    Assign(&'static str, Box<E>, Box<E>),
    Cond(Box<E>, Box<E>, Box<E>),
    And(Box<E>, Box<E>),
    Or(Box<E>, Box<E>),
    Not(Box<E>),
    Bin(&'static str, Box<E>, Box<E>),
    Cmp(&'static str, Box<E>, Box<E>),
    Match(bool, Box<E>, Box<E>),
    In(Vec<E>, String),
    Concat(Box<E>, Box<E>),
    Neg(Box<E>),
    Plus(Box<E>),
    Incr {
        pre: bool,
        delta: f64,
        lv: Box<E>,
    },
    Call(String, Vec<E>),
    Builtin(String, Vec<E>),
    Getline {
        var: Option<Box<E>>,
        file: Option<Box<E>>,
    },
    Group(Box<E>),
}

#[derive(Debug, Clone)]
enum Redir {
    None,
    Write(E),
    Append(E),
}

#[derive(Debug, Clone)]
enum S {
    Print(Vec<E>, Redir),
    Printf(Vec<E>, Redir),
    Expr(E),
    If(E, Box<S>, Option<Box<S>>),
    While(E, Box<S>),
    Do(Box<S>, E),
    For(Option<E>, Option<E>, Option<E>, Box<S>),
    ForIn(String, String, Box<S>),
    Block(Vec<S>),
    Next,
    Exit(Option<E>),
    Return(Option<E>),
    Break,
    Continue,
    Delete(String, Option<Vec<E>>),
}

#[derive(Debug, Clone)]
enum Pat {
    Begin,
    End,
    All,
    Expr(E),
    Range(E, E),
}

struct Func {
    params: Vec<String>,
    body: Vec<S>,
}

struct Prog {
    items: Vec<(Pat, Option<Vec<S>>)>,
    funcs: HashMap<String, Rc<Func>>,
}

// ---- parser ----------------------------------------------------------------------------

struct P {
    t: Vec<T>,
    i: usize,
    no_gt: usize,
    no_in: usize,
}

type R<X> = Result<X, String>;

impl P {
    fn peek(&self) -> &T {
        &self.t[self.i]
    }
    fn next(&mut self) -> T {
        let t = self.t[self.i].clone();
        if self.i + 1 < self.t.len() {
            self.i += 1;
        }
        t
    }
    fn is_op(&self, op: &str) -> bool {
        matches!(self.peek(), T::Op(o) if *o == op)
    }
    fn is_kw(&self, k: &str) -> bool {
        matches!(self.peek(), T::Kw(o) if *o == k)
    }
    fn expect(&mut self, op: &str) -> R<()> {
        if self.is_op(op) {
            self.next();
            Ok(())
        } else {
            Err(format!(
                "syntax error: expected `{op}' near {:?}",
                self.peek()
            ))
        }
    }
    fn nls(&mut self) {
        while matches!(self.peek(), T::Nl) {
            self.next();
        }
    }
    fn opt_nls(&mut self) {
        while matches!(self.peek(), T::Nl) || self.is_op(";") {
            self.next();
        }
    }

    fn program(&mut self) -> R<Prog> {
        let mut items = Vec::new();
        let mut funcs = HashMap::new();
        loop {
            self.opt_nls();
            if matches!(self.peek(), T::Eof) {
                break;
            }
            if self.is_kw("function") || self.is_kw("func") {
                self.next();
                let name = match self.next() {
                    T::FuncName(n) | T::Name(n) => n,
                    _ => return Err("syntax error: function name".into()),
                };
                self.expect("(")?;
                let mut params = Vec::new();
                while !self.is_op(")") {
                    match self.next() {
                        T::Name(n) => params.push(n),
                        _ => return Err("syntax error: parameter list".into()),
                    }
                    if self.is_op(",") {
                        self.next();
                        self.nls();
                    }
                }
                self.expect(")")?;
                self.nls();
                let body = self.block()?;
                funcs.insert(name, Rc::new(Func { params, body }));
                continue;
            }
            let pat = if self.is_kw("BEGIN") {
                self.next();
                Pat::Begin
            } else if self.is_kw("END") {
                self.next();
                Pat::End
            } else if self.is_op("{") {
                Pat::All
            } else {
                let a = self.expr()?;
                if self.is_op(",") {
                    self.next();
                    self.nls();
                    let b = self.expr()?;
                    Pat::Range(a, b)
                } else {
                    Pat::Expr(a)
                }
            };
            let action = if self.is_op("{") {
                Some(self.block()?)
            } else {
                None
            };
            if matches!(pat, Pat::Begin | Pat::End) && action.is_none() {
                return Err("syntax error: BEGIN/END need an action".into());
            }
            items.push((pat, action));
        }
        Ok(Prog { items, funcs })
    }

    fn block(&mut self) -> R<Vec<S>> {
        self.expect("{")?;
        let mut v = Vec::new();
        loop {
            self.opt_nls();
            if self.is_op("}") {
                self.next();
                return Ok(v);
            }
            if matches!(self.peek(), T::Eof) {
                return Err("syntax error: missing `}'".into());
            }
            v.push(self.stmt()?);
        }
    }

    fn simple_end(&mut self) -> R<()> {
        if self.is_op(";") || matches!(self.peek(), T::Nl) {
            self.next();
            return Ok(());
        }
        if self.is_op("}") || matches!(self.peek(), T::Eof) {
            return Ok(());
        }
        Err(format!("syntax error near {:?}", self.peek()))
    }

    fn body(&mut self) -> R<S> {
        self.nls();
        if self.is_op(";") {
            self.next();
            return Ok(S::Block(Vec::new()));
        }
        self.stmt()
    }

    fn stmt(&mut self) -> R<S> {
        if self.is_op("{") {
            return Ok(S::Block(self.block()?));
        }
        if let T::Kw(k) = self.peek().clone() {
            match k {
                "if" => {
                    self.next();
                    self.expect("(")?;
                    let c = self.expr()?;
                    self.expect(")")?;
                    let then = self.body()?;
                    // `else` may follow newlines or a `;`.
                    let save = self.i;
                    self.opt_nls();
                    if self.is_kw("else") {
                        self.next();
                        let e = self.body()?;
                        return Ok(S::If(c, Box::new(then), Some(Box::new(e))));
                    }
                    self.i = save;
                    return Ok(S::If(c, Box::new(then), None));
                }
                "while" => {
                    self.next();
                    self.expect("(")?;
                    let c = self.expr()?;
                    self.expect(")")?;
                    if self.is_op(";") {
                        self.next();
                        return Ok(S::While(c, Box::new(S::Block(Vec::new()))));
                    }
                    let b = self.body()?;
                    return Ok(S::While(c, Box::new(b)));
                }
                "do" => {
                    self.next();
                    let b = self.body()?;
                    self.opt_nls();
                    if !self.is_kw("while") {
                        return Err("syntax error: do without while".into());
                    }
                    self.next();
                    self.expect("(")?;
                    let c = self.expr()?;
                    self.expect(")")?;
                    self.simple_end()?;
                    return Ok(S::Do(Box::new(b), c));
                }
                "for" => {
                    self.next();
                    self.expect("(")?;
                    // for (k in arr)
                    if let (T::Name(v), T::Kw("in"), T::Name(arr), T::Op(")")) = (
                        self.t[self.i].clone(),
                        self.t[self.i + 1].clone(),
                        self.t.get(self.i + 2).cloned().unwrap_or(T::Eof),
                        self.t.get(self.i + 3).cloned().unwrap_or(T::Eof),
                    ) {
                        self.i += 4;
                        let b = self.body()?;
                        return Ok(S::ForIn(v, arr, Box::new(b)));
                    }
                    let init = if self.is_op(";") {
                        None
                    } else {
                        Some(self.simple_or_expr()?)
                    };
                    self.expect(";")?;
                    self.nls();
                    let cond = if self.is_op(";") {
                        None
                    } else {
                        Some(self.expr()?)
                    };
                    self.expect(";")?;
                    self.nls();
                    let step = if self.is_op(")") {
                        None
                    } else {
                        Some(self.simple_or_expr()?)
                    };
                    self.expect(")")?;
                    if self.is_op(";") {
                        self.next();
                        return Ok(S::For(init, cond, step, Box::new(S::Block(Vec::new()))));
                    }
                    let b = self.body()?;
                    return Ok(S::For(init, cond, step, Box::new(b)));
                }
                "next" | "nextfile" => {
                    self.next();
                    self.simple_end()?;
                    return Ok(S::Next);
                }
                "break" => {
                    self.next();
                    self.simple_end()?;
                    return Ok(S::Break);
                }
                "continue" => {
                    self.next();
                    self.simple_end()?;
                    return Ok(S::Continue);
                }
                "exit" | "return" => {
                    self.next();
                    let v = if self.is_op(";")
                        || self.is_op("}")
                        || matches!(self.peek(), T::Nl | T::Eof)
                    {
                        None
                    } else {
                        Some(self.expr()?)
                    };
                    self.simple_end()?;
                    return Ok(if k == "exit" {
                        S::Exit(v)
                    } else {
                        S::Return(v)
                    });
                }
                "delete" => {
                    self.next();
                    let name = match self.next() {
                        T::Name(n) => n,
                        _ => return Err("syntax error: delete".into()),
                    };
                    let subs = if self.is_op("[") {
                        self.next();
                        let v = self.expr_list()?;
                        self.expect("]")?;
                        Some(v)
                    } else {
                        None
                    };
                    self.simple_end()?;
                    return Ok(S::Delete(name, subs));
                }
                "print" | "printf" => {
                    self.next();
                    self.no_gt += 1;
                    let args = if self.is_op(";")
                        || self.is_op("}")
                        || self.is_op(">")
                        || self.is_op(">>")
                        || self.is_op("|")
                        || matches!(self.peek(), T::Nl | T::Eof)
                    {
                        Vec::new()
                    } else if self.is_op("(") {
                        // `print (a, b) > f` or `print (a)(b)`.
                        let save = self.i;
                        self.next();
                        self.no_gt -= 1;
                        let list = self.expr_list();
                        self.no_gt += 1;
                        if let Ok(list) = list {
                            if self.is_op(")") {
                                self.next();
                                if self.is_op(";")
                                    || self.is_op("}")
                                    || self.is_op(">")
                                    || self.is_op(">>")
                                    || self.is_op("|")
                                    || matches!(self.peek(), T::Nl | T::Eof)
                                {
                                    list
                                } else {
                                    self.i = save;
                                    self.expr_list()?
                                }
                            } else {
                                self.i = save;
                                self.expr_list()?
                            }
                        } else {
                            self.i = save;
                            self.expr_list()?
                        }
                    } else {
                        self.expr_list()?
                    };
                    self.no_gt -= 1;
                    let redir = if self.is_op(">") {
                        self.next();
                        Redir::Write(self.concat()?)
                    } else if self.is_op(">>") {
                        self.next();
                        Redir::Append(self.concat()?)
                    } else if self.is_op("|") {
                        return Err("unsupported feature: pipes to commands".into());
                    } else {
                        Redir::None
                    };
                    self.simple_end()?;
                    return Ok(if k == "print" {
                        S::Print(args, redir)
                    } else {
                        S::Printf(args, redir)
                    });
                }
                _ => {}
            }
        }
        if self.is_op(";") {
            self.next();
            return Ok(S::Block(Vec::new()));
        }
        let e = self.expr()?;
        self.simple_end()?;
        Ok(S::Expr(e))
    }

    fn simple_or_expr(&mut self) -> R<E> {
        self.expr()
    }

    fn expr_list(&mut self) -> R<Vec<E>> {
        let mut v = vec![self.expr()?];
        while self.is_op(",") {
            self.next();
            self.nls();
            v.push(self.expr()?);
        }
        Ok(v)
    }

    fn expr(&mut self) -> R<E> {
        self.ternary()
    }

    fn is_lvalue(e: &E) -> bool {
        matches!(e, E::Var(_) | E::Field(_) | E::Index(..))
    }

    fn ternary(&mut self) -> R<E> {
        let c = self.or()?;
        if self.is_op("?") {
            self.next();
            self.nls();
            let a = self.ternary()?;
            self.nls();
            self.expect(":")?;
            self.nls();
            let b = self.ternary()?;
            return Ok(E::Cond(Box::new(c), Box::new(a), Box::new(b)));
        }
        for op in ["=", "+=", "-=", "*=", "/=", "%=", "^=", "**="] {
            if self.is_op(op) && Self::is_lvalue(&c) {
                self.next();
                self.nls();
                let r = self.ternary()?;
                let op: &'static str = match op {
                    "**=" => "^=",
                    o => OPS.iter().find(|x| **x == o).copied().unwrap(),
                };
                return Ok(E::Assign(op, Box::new(c), Box::new(r)));
            }
        }
        Ok(c)
    }

    fn or(&mut self) -> R<E> {
        let mut l = self.and()?;
        while self.is_op("||") {
            self.next();
            self.nls();
            let r = self.and()?;
            l = E::Or(Box::new(l), Box::new(r));
        }
        Ok(l)
    }

    fn and(&mut self) -> R<E> {
        let mut l = self.in_()?;
        while self.is_op("&&") {
            self.next();
            self.nls();
            let r = self.in_()?;
            l = E::And(Box::new(l), Box::new(r));
        }
        Ok(l)
    }

    fn in_(&mut self) -> R<E> {
        let mut l = self.matching()?;
        while self.no_in == 0 && self.is_kw("in") {
            self.next();
            let arr = match self.next() {
                T::Name(n) => n,
                _ => return Err("syntax error: in".into()),
            };
            let subs = match l {
                E::Group(g) => vec![*g],
                other => vec![other],
            };
            l = E::In(subs, arr);
        }
        Ok(l)
    }

    fn matching(&mut self) -> R<E> {
        let mut l = self.compare()?;
        loop {
            if self.is_op("~") || self.is_op("!~") {
                let neg = self.is_op("!~");
                self.next();
                let r = self.compare()?;
                l = E::Match(neg, Box::new(l), Box::new(r));
            } else {
                return Ok(l);
            }
        }
    }

    fn compare(&mut self) -> R<E> {
        let l = self.concat()?;
        for op in ["<", "<=", "!=", "==", ">", ">="] {
            if self.is_op(op) && !(op == ">" && self.no_gt > 0) {
                self.next();
                let r = self.concat()?;
                let op: &'static str = OPS.iter().find(|x| **x == op).copied().unwrap();
                return Ok(E::Cmp(op, Box::new(l), Box::new(r)));
            }
        }
        Ok(l)
    }

    fn starts_operand(&self) -> bool {
        match self.peek() {
            T::Num(_) | T::Str(_) | T::Re(_) | T::Name(_) | T::FuncName(_) | T::Builtin(_) => true,
            T::Op(o) => matches!(*o, "$" | "!" | "(" | "-" | "+" | "++" | "--"),
            T::Kw("getline") => false,
            _ => false,
        }
    }

    fn concat(&mut self) -> R<E> {
        let mut l = self.additive()?;
        while self.starts_operand() && !self.is_kw("in") {
            // `a -1` is subtraction, handled in additive; here only a fresh operand starts.
            if self.is_op("-") || self.is_op("+") {
                break;
            }
            let r = self.additive()?;
            l = E::Concat(Box::new(l), Box::new(r));
        }
        Ok(l)
    }

    fn additive(&mut self) -> R<E> {
        let mut l = self.mult()?;
        loop {
            let op = if self.is_op("+") {
                "+"
            } else if self.is_op("-") {
                "-"
            } else {
                return Ok(l);
            };
            self.next();
            let r = self.mult()?;
            l = E::Bin(op, Box::new(l), Box::new(r));
        }
    }

    fn mult(&mut self) -> R<E> {
        let mut l = self.unary()?;
        loop {
            let op = if self.is_op("*") {
                "*"
            } else if self.is_op("/") {
                "/"
            } else if self.is_op("%") {
                "%"
            } else {
                return Ok(l);
            };
            self.next();
            let r = self.unary()?;
            l = E::Bin(op, Box::new(l), Box::new(r));
        }
    }

    fn unary(&mut self) -> R<E> {
        if self.is_op("!") {
            self.next();
            return Ok(E::Not(Box::new(self.unary()?)));
        }
        if self.is_op("-") {
            self.next();
            return Ok(E::Neg(Box::new(self.unary()?)));
        }
        if self.is_op("+") {
            self.next();
            return Ok(E::Plus(Box::new(self.unary()?)));
        }
        self.power()
    }

    fn power(&mut self) -> R<E> {
        let base = self.postfix()?;
        if self.is_op("^") || self.is_op("**") {
            self.next();
            let e = self.unary_pow()?;
            return Ok(E::Bin("^", Box::new(base), Box::new(e)));
        }
        Ok(base)
    }

    fn unary_pow(&mut self) -> R<E> {
        if self.is_op("-") {
            self.next();
            return Ok(E::Neg(Box::new(self.unary_pow()?)));
        }
        self.power()
    }

    fn postfix(&mut self) -> R<E> {
        if self.is_op("++") || self.is_op("--") {
            let delta = if self.is_op("++") { 1.0 } else { -1.0 };
            self.next();
            let lv = self.primary()?;
            return Ok(E::Incr {
                pre: true,
                delta,
                lv: Box::new(lv),
            });
        }
        let e = self.primary()?;
        if Self::is_lvalue(&e) && (self.is_op("++") || self.is_op("--")) {
            let delta = if self.is_op("++") { 1.0 } else { -1.0 };
            self.next();
            return Ok(E::Incr {
                pre: false,
                delta,
                lv: Box::new(e),
            });
        }
        Ok(e)
    }

    fn primary(&mut self) -> R<E> {
        match self.next() {
            T::Num(n) => Ok(E::Num(n)),
            T::Str(s) => Ok(E::Str(s)),
            T::Re(r) => Ok(E::Re(r)),
            T::Op("$") => {
                let e = if self.is_op("++") || self.is_op("--") {
                    self.postfix()?
                } else {
                    self.primary()?
                };
                Ok(E::Field(Box::new(e)))
            }
            T::Op("(") => {
                self.no_in += 0;
                let saved = self.no_gt;
                self.no_gt = 0;
                let first = self.expr()?;
                if self.is_op(",") {
                    // (a, b) in arr
                    let mut v = vec![first];
                    while self.is_op(",") {
                        self.next();
                        v.push(self.expr()?);
                    }
                    self.expect(")")?;
                    self.no_gt = saved;
                    if !self.is_kw("in") {
                        return Err("syntax error: grouping".into());
                    }
                    self.next();
                    let arr = match self.next() {
                        T::Name(n) => n,
                        _ => return Err("syntax error: in".into()),
                    };
                    return Ok(E::In(v, arr));
                }
                self.expect(")")?;
                self.no_gt = saved;
                Ok(E::Group(Box::new(first)))
            }
            T::Name(n) => {
                if self.is_op("[") {
                    self.next();
                    let subs = self.expr_list()?;
                    self.expect("]")?;
                    return Ok(E::Index(n, subs));
                }
                Ok(E::Var(n))
            }
            T::FuncName(n) => {
                self.expect("(")?;
                let args = if self.is_op(")") {
                    Vec::new()
                } else {
                    self.expr_list()?
                };
                self.expect(")")?;
                Ok(E::Call(n, args))
            }
            T::Builtin(n) => {
                let args = if self.is_op("(") {
                    self.next();
                    let a = if self.is_op(")") {
                        Vec::new()
                    } else {
                        self.expr_list()?
                    };
                    self.expect(")")?;
                    a
                } else if n == "length" {
                    Vec::new()
                } else {
                    return Err(format!("syntax error: {n} needs arguments"));
                };
                Ok(E::Builtin(n, args))
            }
            T::Kw("getline") => {
                let var = if matches!(self.peek(), T::Name(_)) || self.is_op("$") {
                    Some(Box::new(self.primary()?))
                } else {
                    None
                };
                let file = if self.is_op("<") {
                    self.next();
                    Some(Box::new(self.primary()?))
                } else {
                    None
                };
                Ok(E::Getline { var, file })
            }
            t => Err(format!("syntax error near {t:?}")),
        }
    }
}

// ---- runtime ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
enum V {
    Num(f64),
    Str(String),
    /// Input text that may compare as a number.
    StrNum(String),
}

type Arr = Rc<RefCell<HashMap<String, V>>>;

#[derive(Clone)]
enum Cell {
    Val(V),
    Arr(Arr),
}

enum Ctl {
    Next,
    Exit(i32),
    Return(V),
    Break,
    Continue,
    Err(String),
}

fn looks_numeric(s: &str) -> Option<f64> {
    let t = s.trim();
    if t.is_empty() {
        return None;
    }
    let lower = t.to_ascii_lowercase();
    if lower.contains("inf") || lower.contains("nan") || lower.starts_with("0x") {
        return None;
    }
    t.parse::<f64>().ok()
}

/// The numeric value of a string: its longest numeric prefix.
fn str_num(s: &str) -> f64 {
    let t = s.trim_start();
    let b = t.as_bytes();
    let mut e = 0;
    if e < b.len() && (b[e] == b'+' || b[e] == b'-') {
        e += 1;
    }
    let ds = e;
    while e < b.len() && b[e].is_ascii_digit() {
        e += 1;
    }
    if e < b.len() && b[e] == b'.' {
        e += 1;
        while e < b.len() && b[e].is_ascii_digit() {
            e += 1;
        }
    }
    if e == ds {
        return 0.0;
    }
    if e < b.len() && (b[e] == b'e' || b[e] == b'E') {
        let mut k = e + 1;
        if k < b.len() && (b[k] == b'+' || b[k] == b'-') {
            k += 1;
        }
        if k < b.len() && b[k].is_ascii_digit() {
            while k < b.len() && b[k].is_ascii_digit() {
                k += 1;
            }
            e = k;
        }
    }
    t[..e].parse().unwrap_or(0.0)
}

fn num_to_str(n: f64, fmt: &str) -> String {
    if n == n.trunc() && n.abs() < 1e16 {
        return format!("{}", n as i64);
    }
    if n.is_nan() {
        return "nan".into();
    }
    if n.is_infinite() {
        return if n > 0.0 { "inf".into() } else { "-inf".into() };
    }
    let (out, _) = crate::builtins::format(fmt, &[repr(n)], &mut 0, false);
    out
}

fn repr(n: f64) -> String {
    format!("{n:e}")
        .parse::<f64>()
        .map(|v| format!("{v}"))
        .unwrap_or_else(|_| n.to_string())
}

struct Awk<'a> {
    globals: HashMap<String, Cell>,
    frames: Vec<HashMap<String, Cell>>,
    funcs: &'a HashMap<String, Rc<Func>>,
    fields: Vec<String>,
    record: String,
    nf: usize,
    res: HashMap<String, Regex>,
    outputs: Vec<(String, Vec<u8>)>,
    readers: HashMap<String, (Vec<u8>, usize)>,
    rand_state: u64,
    depth: usize,
    sh: &'a Shell,
    io: &'a Io,
}

impl Awk<'_> {
    fn to_s(&self, v: &V) -> String {
        match v {
            V::Num(n) => num_to_str(*n, &self.gs("CONVFMT")),
            V::Str(s) | V::StrNum(s) => s.clone(),
        }
    }
    fn out_s(&self, v: &V) -> String {
        match v {
            V::Num(n) => num_to_str(*n, &self.gs("OFMT")),
            V::Str(s) | V::StrNum(s) => s.clone(),
        }
    }
    fn to_n(&self, v: &V) -> f64 {
        match v {
            V::Num(n) => *n,
            V::Str(s) | V::StrNum(s) => str_num(s),
        }
    }
    fn truthy(&self, v: &V) -> bool {
        match v {
            V::Num(n) => *n != 0.0,
            V::Str(s) => !s.is_empty(),
            V::StrNum(s) => match looks_numeric(s) {
                Some(n) => n != 0.0,
                None => !s.is_empty(),
            },
        }
    }
    fn gs(&self, name: &str) -> String {
        match self.globals.get(name) {
            Some(Cell::Val(v)) => match v {
                V::Num(n) => format!("{n}"),
                V::Str(s) | V::StrNum(s) => s.clone(),
            },
            _ => String::new(),
        }
    }
    fn set_global(&mut self, name: &str, v: V) {
        self.globals.insert(name.to_string(), Cell::Val(v));
    }

    fn regex(&mut self, src: &str) -> Result<Regex, Ctl> {
        if let Some(r) = self.res.get(src) {
            return Ok(r.clone());
        }
        let r = Regex::new(src, true, false)
            .map_err(|_| Ctl::Err(format!("invalid regular expression: {src}")))?;
        self.res.insert(src.to_string(), r.clone());
        Ok(r)
    }

    fn re_match(&mut self, src: &str, text: &str) -> Result<Option<crate::regex::Match>, Ctl> {
        let r = self.regex(src)?;
        let t: Vec<char> = text.chars().collect();
        r.find_at(&t, 0)
            .map_err(|_| Ctl::Err("regular expression too complex".into()))
    }

    // -- fields --

    fn split_fields(&mut self) {
        let fs = self.gs("FS");
        self.fields = self.split_with(&self.record.clone(), &fs);
        self.nf = self.fields.len();
    }

    fn split_with(&mut self, text: &str, fs: &str) -> Vec<String> {
        if text.is_empty() {
            return Vec::new();
        }
        if fs == " " {
            return text.split_whitespace().map(str::to_string).collect();
        }
        if fs.chars().count() == 1 && fs != "\\" {
            let c = fs.chars().next().unwrap();
            if c == '\t' || !"\\^$.[]|()*+?{}".contains(c) {
                return text.split(c).map(str::to_string).collect();
            }
        }
        let re = match self.regex(fs) {
            Ok(r) => r,
            Err(_) => return vec![text.to_string()],
        };
        let chars: Vec<char> = text.chars().collect();
        let mut out = Vec::new();
        let mut pos = 0;
        let mut start = 0;
        while pos <= chars.len() {
            match re.find_at(&chars, pos) {
                Ok(Some(m)) if m.end > m.start => {
                    out.push(chars[start..m.start].iter().collect());
                    start = m.end;
                    pos = m.end;
                }
                Ok(Some(m)) => pos = m.start + 1,
                _ => break,
            }
        }
        out.push(chars[start..].iter().collect());
        out
    }

    fn rebuild(&mut self) {
        let ofs = self.gs("OFS");
        self.fields.truncate(self.nf);
        while self.fields.len() < self.nf {
            self.fields.push(String::new());
        }
        self.record = self.fields.join(&ofs);
    }

    fn get_field(&self, i: usize) -> V {
        if i == 0 {
            V::StrNum(self.record.clone())
        } else {
            V::StrNum(self.fields.get(i - 1).cloned().unwrap_or_default())
        }
    }

    fn set_field(&mut self, i: usize, v: String) {
        if i == 0 {
            self.record = v;
            self.split_fields();
        } else {
            if i > self.nf {
                self.nf = i;
            }
            while self.fields.len() < self.nf {
                self.fields.push(String::new());
            }
            self.fields[i - 1] = v;
            self.rebuild();
        }
    }

    fn set_record(&mut self, r: String) {
        self.record = r;
        self.split_fields();
    }

    // -- variables --

    fn cell(&mut self, name: &str) -> Option<&mut Cell> {
        if let Some(f) = self.frames.last_mut() {
            if f.contains_key(name) {
                return f.get_mut(name);
            }
        }
        self.globals.get_mut(name)
    }

    fn get_var(&mut self, name: &str) -> V {
        if name == "NF" {
            return V::Num(self.nf as f64);
        }
        match self.cell(name) {
            Some(Cell::Val(v)) => v.clone(),
            _ => V::StrNum(String::new()),
        }
    }

    fn set_var(&mut self, name: &str, v: V) -> Result<(), Ctl> {
        if name == "NF" {
            let n = self.to_n(&v).max(0.0) as usize;
            self.nf = n;
            self.rebuild();
            return Ok(());
        }
        if let Some(f) = self.frames.last_mut() {
            if let Some(c) = f.get_mut(name) {
                if matches!(c, Cell::Arr(_)) {
                    return Err(Ctl::Err(format!(
                        "can't assign to {name}; it's an array name."
                    )));
                }
                *c = Cell::Val(v);
                return Ok(());
            }
        }
        if matches!(self.globals.get(name), Some(Cell::Arr(_))) {
            return Err(Ctl::Err(format!(
                "can't assign to {name}; it's an array name."
            )));
        }
        self.globals.insert(name.to_string(), Cell::Val(v));
        Ok(())
    }

    fn array(&mut self, name: &str) -> Result<Arr, Ctl> {
        if let Some(f) = self.frames.last_mut() {
            if let Some(c) = f.get_mut(name) {
                return match c {
                    Cell::Arr(a) => Ok(a.clone()),
                    Cell::Val(V::StrNum(s)) if s.is_empty() => {
                        let a: Arr = Rc::new(RefCell::new(HashMap::new()));
                        *c = Cell::Arr(a.clone());
                        Ok(a)
                    }
                    _ => Err(Ctl::Err(format!("can't use scalar {name} as array"))),
                };
            }
        }
        match self.globals.get(name) {
            Some(Cell::Arr(a)) => Ok(a.clone()),
            Some(Cell::Val(V::StrNum(s))) if s.is_empty() => {
                let a: Arr = Rc::new(RefCell::new(HashMap::new()));
                self.globals.insert(name.to_string(), Cell::Arr(a.clone()));
                Ok(a)
            }
            Some(_) => Err(Ctl::Err(format!("can't use scalar {name} as array"))),
            None => {
                let a: Arr = Rc::new(RefCell::new(HashMap::new()));
                self.globals.insert(name.to_string(), Cell::Arr(a.clone()));
                Ok(a)
            }
        }
    }

    fn subscript(&mut self, subs: &[E]) -> Result<String, Ctl> {
        let sep = self.gs("SUBSEP");
        let mut parts = Vec::new();
        for s in subs {
            let v = self.eval(s)?;
            parts.push(self.to_s(&v));
        }
        Ok(parts.join(&sep))
    }

    fn assign(&mut self, lv: &E, v: V) -> Result<V, Ctl> {
        match lv {
            E::Var(n) => self.set_var(n, v.clone())?,
            E::Field(i) => {
                let iv = self.eval(i)?;
                let idx = self.to_n(&iv);
                if idx < 0.0 {
                    return Err(Ctl::Err("trying to access out of range field".into()));
                }
                let s = self.to_s(&v);
                self.set_field(idx as usize, s);
            }
            E::Index(n, subs) => {
                let k = self.subscript(subs)?;
                let a = self.array(n)?;
                a.borrow_mut().insert(k, v.clone());
            }
            E::Group(g) => return self.assign(g, v),
            _ => return Err(Ctl::Err("assignment to non-variable".into())),
        }
        Ok(v)
    }

    fn compare(&self, a: &V, b: &V) -> std::cmp::Ordering {
        let num = |v: &V| match v {
            V::Num(n) => Some(*n),
            V::StrNum(s) => looks_numeric(s),
            V::Str(_) => None,
        };
        match (num(a), num(b)) {
            (Some(x), Some(y)) => x.partial_cmp(&y).unwrap_or(std::cmp::Ordering::Equal),
            _ => self.to_s(a).cmp(&self.to_s(b)),
        }
    }

    fn eval(&mut self, e: &E) -> Result<V, Ctl> {
        Ok(match e {
            E::Num(n) => V::Num(*n),
            E::Str(s) => V::Str(s.clone()),
            E::Re(r) => {
                let rec = self.record.clone();
                V::Num(self.re_match(r, &rec)?.is_some() as i32 as f64)
            }
            E::Var(n) => self.get_var(n),
            E::Field(i) => {
                let iv = self.eval(i)?;
                let idx = self.to_n(&iv);
                if idx < 0.0 {
                    return Err(Ctl::Err("trying to access out of range field".into()));
                }
                self.get_field(idx as usize)
            }
            E::Index(n, subs) => {
                let k = self.subscript(subs)?;
                let a = self.array(n)?;
                let mut a = a.borrow_mut();
                a.entry(k).or_insert(V::StrNum(String::new())).clone()
            }
            E::Assign(op, lv, r) => {
                let rv = self.eval(r)?;
                let v = if *op == "=" {
                    rv
                } else {
                    let cur = self.eval(lv)?;
                    let (x, y) = (self.to_n(&cur), self.to_n(&rv));
                    V::Num(arith(&op[..1], x, y)?)
                };
                self.assign(lv, v)?
            }
            E::Cond(c, a, b) => {
                let cv = self.eval(c)?;
                if self.truthy(&cv) {
                    self.eval(a)?
                } else {
                    self.eval(b)?
                }
            }
            E::And(a, b) => {
                let x = self.eval(a)?;
                if !self.truthy(&x) {
                    V::Num(0.0)
                } else {
                    let y = self.eval(b)?;
                    V::Num(self.truthy(&y) as i32 as f64)
                }
            }
            E::Or(a, b) => {
                let x = self.eval(a)?;
                if self.truthy(&x) {
                    V::Num(1.0)
                } else {
                    let y = self.eval(b)?;
                    V::Num(self.truthy(&y) as i32 as f64)
                }
            }
            E::Not(a) => {
                let x = self.eval(a)?;
                V::Num((!self.truthy(&x)) as i32 as f64)
            }
            E::Bin(op, a, b) => {
                let x = self.eval(a)?;
                let y = self.eval(b)?;
                V::Num(arith(op, self.to_n(&x), self.to_n(&y))?)
            }
            E::Cmp(op, a, b) => {
                let x = self.eval(a)?;
                let y = self.eval(b)?;
                let o = self.compare(&x, &y);
                use std::cmp::Ordering::*;
                let r = match *op {
                    "<" => o == Less,
                    "<=" => o != Greater,
                    ">" => o == Greater,
                    ">=" => o != Less,
                    "==" => o == Equal,
                    _ => o != Equal,
                };
                V::Num(r as i32 as f64)
            }
            E::Match(neg, a, b) => {
                let x = self.eval(a)?;
                let text = self.to_s(&x);
                let src = match &**b {
                    E::Re(r) => r.clone(),
                    other => {
                        let v = self.eval(other)?;
                        self.to_s(&v)
                    }
                };
                let m = self.re_match(&src, &text)?.is_some();
                V::Num((m != *neg) as i32 as f64)
            }
            E::In(subs, arr) => {
                let k = self.subscript(subs)?;
                let a = self.array(arr)?;
                let has = a.borrow().contains_key(&k);
                V::Num(has as i32 as f64)
            }
            E::Concat(a, b) => {
                let x = self.eval(a)?;
                let y = self.eval(b)?;
                V::Str(format!("{}{}", self.to_s(&x), self.to_s(&y)))
            }
            E::Neg(a) => {
                let x = self.eval(a)?;
                V::Num(-self.to_n(&x))
            }
            E::Plus(a) => {
                let x = self.eval(a)?;
                V::Num(self.to_n(&x))
            }
            E::Incr { pre, delta, lv } => {
                let cur = self.eval(lv)?;
                let n = self.to_n(&cur);
                self.assign(lv, V::Num(n + delta))?;
                V::Num(if *pre { n + delta } else { n })
            }
            E::Group(g) => self.eval(g)?,
            E::Call(name, args) => self.call(name, args)?,
            E::Builtin(name, args) => self.builtin(name, args)?,
            E::Getline { var, file } => self.getline(var.as_deref(), file.as_deref())?,
        })
    }

    fn getline(&mut self, var: Option<&E>, file: Option<&E>) -> Result<V, Ctl> {
        let line = match file {
            Some(f) => {
                let fv = self.eval(f)?;
                let name = self.to_s(&fv);
                if !self.readers.contains_key(&name) {
                    let data = if name == "-" || name == "/dev/stdin" {
                        Ok(self.io.read_all())
                    } else {
                        read_file(self.sh, &name)
                    };
                    match data {
                        Ok(d) => {
                            self.readers.insert(name.clone(), (d, 0));
                        }
                        Err(_) => return Ok(V::Num(-1.0)),
                    }
                }
                let (d, pos) = self.readers.get_mut(&name).unwrap();
                if *pos >= d.len() {
                    return Ok(V::Num(0.0));
                }
                let end = d[*pos..]
                    .iter()
                    .position(|&b| b == b'\n')
                    .map(|p| *pos + p)
                    .unwrap_or(d.len());
                let l = s(&d[*pos..end]);
                *pos = (end + 1).min(d.len().max(end + 1));
                l
            }
            None => match self.io.read_line() {
                Some(l) => {
                    let nr = {
                        let v = self.get_var("NR");
                        self.to_n(&v)
                    } + 1.0;
                    self.set_global("NR", V::Num(nr));
                    let fnr = {
                        let v = self.get_var("FNR");
                        self.to_n(&v)
                    } + 1.0;
                    self.set_global("FNR", V::Num(fnr));
                    s(&l)
                }
                None => return Ok(V::Num(0.0)),
            },
        };
        match var {
            Some(v) => {
                self.assign(v, V::StrNum(line))?;
            }
            None => {
                self.set_record(line);
                if file.is_some() {
                    let nr = {
                        let v = self.get_var("NR");
                        self.to_n(&v)
                    } + 1.0;
                    self.set_global("NR", V::Num(nr));
                }
            }
        }
        Ok(V::Num(1.0))
    }

    fn call(&mut self, name: &str, args: &[E]) -> Result<V, Ctl> {
        let f = match self.funcs.get(name) {
            Some(f) => f.clone(),
            None => return Err(Ctl::Err(format!("calling undefined function {name}"))),
        };
        if args.len() > f.params.len() {
            return Err(Ctl::Err(format!(
                "function {name} called with too many arguments"
            )));
        }
        if self.depth > 500 {
            return Err(Ctl::Err("function call nesting too deep".into()));
        }
        let mut frame = HashMap::new();
        for (i, p) in f.params.iter().enumerate() {
            let cell = match args.get(i) {
                Some(E::Var(n)) => {
                    let is_arr = match self.frames.last().and_then(|fr| fr.get(n)) {
                        Some(Cell::Arr(a)) => Some(a.clone()),
                        Some(_) => None,
                        None => match self.globals.get(n) {
                            Some(Cell::Arr(a)) => Some(a.clone()),
                            _ => None,
                        },
                    };
                    match is_arr {
                        Some(a) => Cell::Arr(a),
                        None => Cell::Val(self.get_var(n)),
                    }
                }
                Some(e) => Cell::Val(self.eval(e)?),
                None => Cell::Val(V::StrNum(String::new())),
            };
            frame.insert(p.clone(), cell);
        }
        self.frames.push(frame);
        self.depth += 1;
        let r = self.run_block(&f.body);
        self.depth -= 1;
        self.frames.pop();
        match r {
            Ok(()) => Ok(V::StrNum(String::new())),
            Err(Ctl::Return(v)) => Ok(v),
            Err(Ctl::Break) | Err(Ctl::Continue) => Ok(V::StrNum(String::new())),
            Err(e) => Err(e),
        }
    }

    fn sub_impl(&mut self, args: &[E], global: bool) -> Result<V, Ctl> {
        if args.len() < 2 {
            return Err(Ctl::Err("sub/gsub need two arguments".into()));
        }
        let src = match &args[0] {
            E::Re(r) => r.clone(),
            e => {
                let v = self.eval(e)?;
                self.to_s(&v)
            }
        };
        let rv = self.eval(&args[1])?;
        let repl = self.to_s(&rv);
        let target = args
            .get(2)
            .cloned()
            .unwrap_or(E::Field(Box::new(E::Num(0.0))));
        let tv = self.eval(&target)?;
        let text = self.to_s(&tv);
        let re = self.regex(&src)?;
        let chars: Vec<char> = text.chars().collect();
        let mut out = String::new();
        let mut pos = 0;
        let mut n = 0;
        while pos <= chars.len() {
            let m = match re
                .find_at(&chars, pos)
                .map_err(|_| Ctl::Err("regular expression too complex".into()))?
            {
                Some(m) => m,
                None => break,
            };
            out.extend(&chars[pos..m.start]);
            let matched: String = chars[m.start..m.end].iter().collect();
            let rc: Vec<char> = repl.chars().collect();
            let mut k = 0;
            while k < rc.len() {
                if rc[k] == '\\' && k + 1 < rc.len() && (rc[k + 1] == '&' || rc[k + 1] == '\\') {
                    out.push(rc[k + 1]);
                    k += 2;
                } else if rc[k] == '&' {
                    out.push_str(&matched);
                    k += 1;
                } else {
                    out.push(rc[k]);
                    k += 1;
                }
            }
            n += 1;
            if m.end == m.start {
                if m.end < chars.len() {
                    out.push(chars[m.end]);
                }
                pos = m.end + 1;
            } else {
                pos = m.end;
            }
            if !global {
                break;
            }
        }
        if n > 0 {
            if pos < chars.len() {
                out.extend(&chars[pos..]);
            }
            self.assign(&target, V::Str(out))?;
        }
        Ok(V::Num(n as f64))
    }

    fn builtin(&mut self, name: &str, args: &[E]) -> Result<V, Ctl> {
        let nums = |me: &mut Self, i: usize| -> Result<f64, Ctl> {
            match args.get(i) {
                Some(e) => {
                    let v = me.eval(e)?;
                    Ok(me.to_n(&v))
                }
                None => Ok(0.0),
            }
        };
        Ok(match name {
            "length" => match args.first() {
                None => V::Num(self.record.chars().count() as f64),
                Some(E::Var(n)) if matches!(self.cell(n), Some(Cell::Arr(_))) => {
                    let a = self.array(n)?;
                    let l = a.borrow().len();
                    V::Num(l as f64)
                }
                Some(e) => {
                    let v = self.eval(e)?;
                    V::Num(self.to_s(&v).chars().count() as f64)
                }
            },
            "substr" => {
                let v = self.eval(
                    args.first()
                        .ok_or(Ctl::Err("substr needs arguments".into()))?,
                )?;
                let t: Vec<char> = self.to_s(&v).chars().collect();
                let m = nums(self, 1)?;
                let start = m.round();
                let len = if args.len() > 2 {
                    nums(self, 2)?.round()
                } else {
                    f64::INFINITY
                };
                let from = start.max(1.0);
                let to = (start + len).min(t.len() as f64 + 1.0);
                if to <= from {
                    V::Str(String::new())
                } else {
                    V::Str(t[(from as usize - 1)..(to as usize - 1)].iter().collect())
                }
            }
            "index" => {
                let a = self.eval(&args[0])?;
                let b = self.eval(
                    args.get(1)
                        .ok_or(Ctl::Err("index needs two arguments".into()))?,
                )?;
                let (x, y) = (self.to_s(&a), self.to_s(&b));
                V::Num(x.find(&y).map(|i| x[..i].chars().count() + 1).unwrap_or(0) as f64)
            }
            "split" => {
                let v = self.eval(&args[0])?;
                let text = self.to_s(&v);
                let arr = match args.get(1) {
                    Some(E::Var(n)) => n.clone(),
                    _ => return Err(Ctl::Err("split: second argument must be an array".into())),
                };
                let fs = match args.get(2) {
                    Some(E::Re(r)) => r.clone(),
                    Some(e) => {
                        let v = self.eval(e)?;
                        self.to_s(&v)
                    }
                    None => self.gs("FS"),
                };
                let parts = self.split_with(&text, &fs);
                let a = self.array(&arr)?;
                let mut a = a.borrow_mut();
                a.clear();
                for (i, p) in parts.iter().enumerate() {
                    a.insert((i + 1).to_string(), V::StrNum(p.clone()));
                }
                V::Num(parts.len() as f64)
            }
            "sub" => self.sub_impl(args, false)?,
            "gsub" => self.sub_impl(args, true)?,
            "match" => {
                let v = self.eval(&args[0])?;
                let text = self.to_s(&v);
                let src = match args.get(1) {
                    Some(E::Re(r)) => r.clone(),
                    Some(e) => {
                        let v = self.eval(e)?;
                        self.to_s(&v)
                    }
                    None => return Err(Ctl::Err("match needs two arguments".into())),
                };
                match self.re_match(&src, &text)? {
                    Some(m) => {
                        self.set_global("RSTART", V::Num((m.start + 1) as f64));
                        self.set_global("RLENGTH", V::Num((m.end - m.start) as f64));
                        V::Num((m.start + 1) as f64)
                    }
                    None => {
                        self.set_global("RSTART", V::Num(0.0));
                        self.set_global("RLENGTH", V::Num(-1.0));
                        V::Num(0.0)
                    }
                }
            }
            "sprintf" => {
                let mut vals = Vec::new();
                for a in args {
                    vals.push(self.eval(a)?);
                }
                if vals.is_empty() {
                    V::Str(String::new())
                } else {
                    V::Str(self.format(&vals))
                }
            }
            "tolower" | "toupper" => {
                let v = self.eval(&args[0])?;
                let t = self.to_s(&v);
                V::Str(if name == "tolower" {
                    t.to_lowercase()
                } else {
                    t.to_uppercase()
                })
            }
            "int" => V::Num(nums(self, 0)?.trunc()),
            "sqrt" => V::Num(nums(self, 0)?.sqrt()),
            "exp" => V::Num(nums(self, 0)?.exp()),
            "log" => V::Num(nums(self, 0)?.ln()),
            "sin" => V::Num(nums(self, 0)?.sin()),
            "cos" => V::Num(nums(self, 0)?.cos()),
            "atan2" => {
                let y = nums(self, 0)?;
                let x = nums(self, 1)?;
                V::Num(y.atan2(x))
            }
            "rand" => {
                // xorshift64*; deterministic until srand, as in awk.
                let mut x = self.rand_state;
                x ^= x >> 12;
                x ^= x << 25;
                x ^= x >> 27;
                self.rand_state = x;
                V::Num((x.wrapping_mul(0x2545F4914F6CDD1D) >> 11) as f64 / (1u64 << 53) as f64)
            }
            "srand" => {
                let prev = self.rand_state;
                let seed = if args.is_empty() {
                    super::now() as f64
                } else {
                    nums(self, 0)?
                };
                self.rand_state = (seed as i64 as u64) ^ 0x9E3779B97F4A7C15 | 1;
                V::Num(prev as f64)
            }
            "close" | "fflush" => V::Num(0.0),
            "system" => return Err(Ctl::Err("unsupported feature: system".into())),
            other => return Err(Ctl::Err(format!("unknown function {other}"))),
        })
    }

    /// printf/sprintf: each argument converted the way its conversion needs.
    fn format(&self, vals: &[V]) -> String {
        let fmt = self.to_s(&vals[0]);
        let mut convs = Vec::new();
        let c: Vec<char> = fmt.chars().collect();
        let mut i = 0;
        while i < c.len() {
            if c[i] == '%' {
                i += 1;
                if c.get(i) == Some(&'%') {
                    i += 1;
                    continue;
                }
                while i < c.len() && "-0+ #".contains(c[i]) {
                    i += 1;
                }
                while i < c.len() && (c[i].is_ascii_digit() || c[i] == '.' || c[i] == '*') {
                    if c[i] == '*' {
                        convs.push('d');
                    }
                    i += 1;
                }
                if let Some(&k) = c.get(i) {
                    convs.push(k);
                }
            }
            i += 1;
        }
        let mut args = Vec::new();
        for (k, v) in vals[1..].iter().enumerate() {
            let conv = convs.get(k).copied().unwrap_or('s');
            args.push(match conv {
                'd' | 'i' | 'o' | 'x' | 'X' | 'u' => format!("{}", self.to_n(v).trunc() as i64),
                'e' | 'E' | 'f' | 'F' | 'g' | 'G' => repr(self.to_n(v)),
                'c' => match v {
                    V::Num(n) => char::from_u32(*n as u32)
                        .map(|c| c.to_string())
                        .unwrap_or_default(),
                    other => self.to_s(other),
                },
                _ => self.out_s(v),
            });
        }
        let (out, _) = crate::builtins::format(&fmt, &args, &mut 0, false);
        out
    }

    fn emit(&mut self, redir: &Redir, text: &str) -> Result<(), Ctl> {
        match redir {
            Redir::None => {
                self.io.print(text);
                Ok(())
            }
            Redir::Write(f) | Redir::Append(f) => {
                let fv = self.eval(f)?;
                let name = self.to_s(&fv);
                if name == "/dev/stdout" || name == "-" {
                    self.io.print(text);
                    return Ok(());
                }
                if name == "/dev/stderr" {
                    self.io.eprint(text);
                    return Ok(());
                }
                match self.outputs.iter_mut().find(|(n, _)| *n == name) {
                    Some((_, buf)) => buf.extend_from_slice(text.as_bytes()),
                    None => {
                        if matches!(redir, Redir::Write(_)) {
                            if let Err(e) = super::write_file(self.sh, &name, b"") {
                                return Err(Ctl::Err(format!("can't redirect to {name}: {e}")));
                            }
                        }
                        self.outputs.push((name, text.as_bytes().to_vec()));
                    }
                }
                Ok(())
            }
        }
    }

    fn run_block(&mut self, b: &[S]) -> Result<(), Ctl> {
        for st in b {
            self.exec(st)?;
        }
        Ok(())
    }

    fn exec(&mut self, st: &S) -> Result<(), Ctl> {
        match st {
            S::Print(args, redir) => {
                let text = if args.is_empty() {
                    self.record.clone()
                } else {
                    let ofs = self.gs("OFS");
                    let mut parts = Vec::new();
                    for a in args {
                        let v = self.eval(a)?;
                        parts.push(self.out_s(&v));
                    }
                    parts.join(&ofs)
                };
                let ors = self.gs("ORS");
                self.emit(redir, &format!("{text}{ors}"))?;
            }
            S::Printf(args, redir) => {
                if args.is_empty() {
                    return Err(Ctl::Err("printf: no format".into()));
                }
                let mut vals = Vec::new();
                for a in args {
                    vals.push(self.eval(a)?);
                }
                let text = self.format(&vals);
                self.emit(redir, &text)?;
            }
            S::Expr(e) => {
                self.eval(e)?;
            }
            S::If(c, a, b) => {
                let v = self.eval(c)?;
                if self.truthy(&v) {
                    self.exec(a)?;
                } else if let Some(b) = b {
                    self.exec(b)?;
                }
            }
            S::While(c, b) => loop {
                let v = self.eval(c)?;
                if !self.truthy(&v) {
                    break;
                }
                match self.exec(b) {
                    Err(Ctl::Break) => break,
                    Err(Ctl::Continue) | Ok(()) => {}
                    Err(e) => return Err(e),
                }
            },
            S::Do(b, c) => loop {
                match self.exec(b) {
                    Err(Ctl::Break) => break,
                    Err(Ctl::Continue) | Ok(()) => {}
                    Err(e) => return Err(e),
                }
                let v = self.eval(c)?;
                if !self.truthy(&v) {
                    break;
                }
            },
            S::For(init, cond, step, b) => {
                if let Some(i) = init {
                    self.eval(i)?;
                }
                loop {
                    if let Some(c) = cond {
                        let v = self.eval(c)?;
                        if !self.truthy(&v) {
                            break;
                        }
                    }
                    match self.exec(b) {
                        Err(Ctl::Break) => break,
                        Err(Ctl::Continue) | Ok(()) => {}
                        Err(e) => return Err(e),
                    }
                    if let Some(s) = step {
                        self.eval(s)?;
                    }
                }
            }
            S::ForIn(var, arr, b) => {
                let a = self.array(arr)?;
                let mut keys: Vec<String> = a.borrow().keys().cloned().collect();
                // A stable order: numeric keys numerically, then the rest as text.
                keys.sort_by(|x, y| match (x.parse::<f64>(), y.parse::<f64>()) {
                    (Ok(p), Ok(q)) => p.partial_cmp(&q).unwrap_or(std::cmp::Ordering::Equal),
                    (Ok(_), Err(_)) => std::cmp::Ordering::Less,
                    (Err(_), Ok(_)) => std::cmp::Ordering::Greater,
                    _ => x.cmp(y),
                });
                for k in keys {
                    if !a.borrow().contains_key(&k) {
                        continue;
                    }
                    self.set_var(var, V::StrNum(k))?;
                    match self.exec(b) {
                        Err(Ctl::Break) => break,
                        Err(Ctl::Continue) | Ok(()) => {}
                        Err(e) => return Err(e),
                    }
                }
            }
            S::Block(v) => self.run_block(v)?,
            S::Next => return Err(Ctl::Next),
            S::Exit(e) => {
                let code = match e {
                    Some(e) => {
                        let v = self.eval(e)?;
                        self.to_n(&v) as i32
                    }
                    None => 0,
                };
                return Err(Ctl::Exit(code));
            }
            S::Return(e) => {
                let v = match e {
                    Some(e) => self.eval(e)?,
                    None => V::StrNum(String::new()),
                };
                return Err(Ctl::Return(v));
            }
            S::Break => return Err(Ctl::Break),
            S::Continue => return Err(Ctl::Continue),
            S::Delete(n, subs) => {
                let a = self.array(n)?;
                match subs {
                    Some(sv) => {
                        let k = self.subscript(sv)?;
                        a.borrow_mut().remove(&k);
                    }
                    None => a.borrow_mut().clear(),
                }
            }
        }
        Ok(())
    }

    fn flush_outputs(&mut self) -> Result<(), String> {
        use std::io::Write;
        for (name, buf) in std::mem::take(&mut self.outputs) {
            let r = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(self.sh.path(&name))
                .and_then(|mut f| f.write_all(&buf));
            if let Err(e) = r {
                return Err(format!("{name}: {}", crate::exec::io_reason(&e)));
            }
        }
        Ok(())
    }
}

fn arith(op: &str, x: f64, y: f64) -> Result<f64, Ctl> {
    Ok(match op {
        "+" => x + y,
        "-" => x - y,
        "*" => x * y,
        "/" => {
            if y == 0.0 {
                return Err(Ctl::Err("division by zero".into()));
            }
            x / y
        }
        "%" => {
            if y == 0.0 {
                return Err(Ctl::Err("division by zero in %".into()));
            }
            x % y
        }
        "^" => x.powf(y),
        _ => return Err(Ctl::Err(format!("unknown operator {op}"))),
    })
}

fn records(data: &[u8], rs: &str) -> Vec<String> {
    let t = s(data);
    if rs.is_empty() {
        // Paragraph mode: records separated by blank lines.
        let mut v = Vec::new();
        let mut cur = Vec::new();
        for l in t.split('\n') {
            if l.trim().is_empty() {
                if !cur.is_empty() {
                    v.push(cur.join("\n"));
                    cur.clear();
                }
            } else {
                cur.push(l);
            }
        }
        if !cur.is_empty() {
            v.push(cur.join("\n"));
        }
        return v;
    }
    let sep = rs.chars().next().unwrap_or('\n');
    let mut v: Vec<String> = t.split(sep).map(str::to_string).collect();
    if t.ends_with(sep) || t.is_empty() {
        v.pop();
    }
    v
}

pub fn awk(sh: &mut Shell, a: &[String], io: &Io) -> i32 {
    let mut i = 1;
    let mut fs: Option<String> = None;
    let mut assigns: Vec<(String, String)> = Vec::new();
    let mut prog_src: Option<String> = None;
    while i < a.len() {
        let x = &a[i];
        if x == "--" {
            i += 1;
            break;
        }
        if let Some(v) = x.strip_prefix("-F") {
            if v.is_empty() {
                i += 1;
                fs = a.get(i).cloned();
            } else {
                fs = Some(v.to_string());
            }
        } else if let Some(v) = x.strip_prefix("-v") {
            let v = if v.is_empty() {
                i += 1;
                a.get(i).cloned().unwrap_or_default()
            } else {
                v.to_string()
            };
            match v.split_once('=') {
                Some((n, val)) => {
                    assigns.push((n.to_string(), crate::builtins::echo_escapes(val).0))
                }
                None => {
                    io.eprint(&format!("awk: invalid -v argument: {v}\n"));
                    return 2;
                }
            }
        } else if x == "-f" {
            i += 1;
            let f = a.get(i).cloned().unwrap_or_default();
            match read_file(sh, &f) {
                Ok(d) => prog_src = Some(s(&d)),
                Err(e) => {
                    io.eprint(&format!("awk: can't open file {f}: {e}\n"));
                    return 2;
                }
            }
        } else if x.starts_with('-') && x.len() > 1 {
            io.eprint(&format!("awk: unsupported option {x}\n"));
            return 2;
        } else {
            break;
        }
        i += 1;
    }
    let src = match prog_src {
        Some(p) => p,
        None => match a.get(i) {
            Some(p) => {
                i += 1;
                p.clone()
            }
            None => {
                io.eprint("awk: no program given\n");
                return 2;
            }
        },
    };
    let toks = match lex(&src) {
        Ok(t) => t,
        Err(e) => {
            io.eprint(&format!("awk: {e}\n"));
            return 2;
        }
    };
    let prog = match (P {
        t: toks,
        i: 0,
        no_gt: 0,
        no_in: 0,
    })
    .program()
    {
        Ok(p) => p,
        Err(e) => {
            io.eprint(&format!(
                "awk: {e}
"
            ));
            return 2;
        }
    };
    let operands: Vec<String> = a[i..].to_vec();
    let mut st = Awk {
        globals: HashMap::new(),
        frames: Vec::new(),
        funcs: &prog.funcs,
        fields: Vec::new(),
        record: String::new(),
        nf: 0,
        res: HashMap::new(),
        outputs: Vec::new(),
        readers: HashMap::new(),
        rand_state: 0x2545F4914F6CDD1D,
        depth: 0,
        sh,
        io,
    };
    for (k, v) in [
        ("FS", " "),
        ("OFS", " "),
        ("ORS", "\n"),
        ("RS", "\n"),
        ("SUBSEP", "\x1c"),
        ("CONVFMT", "%.6g"),
        ("OFMT", "%.6g"),
    ] {
        st.set_global(k, V::Str(v.into()));
    }
    st.set_global("NR", V::Num(0.0));
    st.set_global("FNR", V::Num(0.0));
    st.set_global("RSTART", V::Num(0.0));
    st.set_global("RLENGTH", V::Num(-1.0));
    st.set_global("FILENAME", V::Str(String::new()));
    if let Some(f) = fs {
        let f = if f == "t" {
            "\t".to_string()
        } else {
            crate::builtins::echo_escapes(&f).0
        };
        st.set_global("FS", V::Str(f));
    }
    for (n, v) in assigns {
        st.set_global(&n, V::StrNum(v));
    }
    {
        let env = sh_env(sh);
        let arr = st.array("ENVIRON").ok();
        if let Some(arr) = arr {
            for (k, v) in env {
                arr.borrow_mut().insert(k, V::StrNum(v));
            }
        }
    }
    let report = |io: &Io, e: &str| {
        io.eprint(&format!("awk: {e}\n"));
    };
    let mut exit_code: Option<i32> = None;
    for (pat, act) in &prog.items {
        if let (Pat::Begin, Some(b)) = (pat, act) {
            match st.run_block(b) {
                Ok(()) | Err(Ctl::Next) => {}
                Err(Ctl::Exit(c)) => {
                    exit_code = Some(c);
                    break;
                }
                Err(Ctl::Err(e)) => {
                    report(io, &e);
                    return 2;
                }
                Err(_) => {}
            }
        }
    }
    let has_main = prog.items.iter().any(|(p, _)| !matches!(p, Pat::Begin));
    let mut range_on = vec![false; prog.items.len()];
    if exit_code.is_none() && has_main {
        let mut srcs: Vec<(String, Option<String>)> = Vec::new();
        for o in &operands {
            if let Some((n, v)) = o.split_once('=') {
                if crate::parse::is_name(n) {
                    srcs.push((format!("={n}"), Some(v.to_string())));
                    continue;
                }
            }
            srcs.push((o.clone(), None));
        }
        if !srcs.iter().any(|(_, v)| v.is_none()) {
            srcs.push(("-".into(), None));
        }
        'files: for (name, assign) in srcs {
            if let Some(v) = assign {
                st.set_global(&name[1..], V::StrNum(v));
                continue;
            }
            let data = if name == "-" {
                io.read_all()
            } else {
                match read_file(sh, &name) {
                    Ok(d) => d,
                    Err(e) => {
                        report(io, &format!("can't open file {name}: {e}"));
                        exit_code = Some(2);
                        continue;
                    }
                }
            };
            st.set_global(
                "FILENAME",
                V::Str(if name == "-" {
                    String::new()
                } else {
                    name.clone()
                }),
            );
            st.set_global("FNR", V::Num(0.0));
            let rs = st.gs("RS");
            for rec in records(&data, &rs) {
                let nr = {
                    let v = st.get_var("NR");
                    st.to_n(&v)
                } + 1.0;
                st.set_global("NR", V::Num(nr));
                let fnr = {
                    let v = st.get_var("FNR");
                    st.to_n(&v)
                } + 1.0;
                st.set_global("FNR", V::Num(fnr));
                st.set_record(rec);
                for (k, (pat, act)) in prog.items.iter().enumerate() {
                    let sel = match pat {
                        Pat::Begin | Pat::End => continue,
                        Pat::All => Ok(true),
                        Pat::Expr(e) => st.eval(e).map(|v| st.truthy(&v)),
                        Pat::Range(x, y) => {
                            if range_on[k] {
                                st.eval(y).map(|v| {
                                    if st.truthy(&v) {
                                        range_on[k] = false;
                                    }
                                    true
                                })
                            } else {
                                match st.eval(x) {
                                    Ok(v) if st.truthy(&v) => st.eval(y).map(|w| {
                                        range_on[k] = !st.truthy(&w);
                                        true
                                    }),
                                    Ok(_) => Ok(false),
                                    Err(e) => Err(e),
                                }
                            }
                        }
                    };
                    let r = match sel {
                        Ok(true) => match act {
                            Some(b) => st.run_block(b),
                            None => {
                                let ors = st.gs("ORS");
                                let line = format!("{}{ors}", st.record);
                                io.print(&line);
                                Ok(())
                            }
                        },
                        Ok(false) => Ok(()),
                        Err(e) => Err(e),
                    };
                    match r {
                        Ok(()) => {}
                        Err(Ctl::Next) => break,
                        Err(Ctl::Exit(c)) => {
                            exit_code = Some(c);
                            break 'files;
                        }
                        Err(Ctl::Err(e)) => {
                            report(io, &e);
                            let _ = st.flush_outputs();
                            return 2;
                        }
                        Err(_) => {}
                    }
                }
            }
        }
    }
    for (pat, act) in &prog.items {
        if let (Pat::End, Some(b)) = (pat, act) {
            match st.run_block(b) {
                Ok(()) | Err(Ctl::Next) => {}
                Err(Ctl::Exit(c)) => {
                    exit_code = Some(c);
                    break;
                }
                Err(Ctl::Err(e)) => {
                    report(io, &e);
                    let _ = st.flush_outputs();
                    return 2;
                }
                Err(_) => {}
            }
        }
    }
    if let Err(e) = st.flush_outputs() {
        report(io, &e);
        return 2;
    }
    exit_code.unwrap_or(0)
}

fn sh_env(sh: &Shell) -> Vec<(String, String)> {
    sh.exported()
}
