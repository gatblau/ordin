//! Lexer and recursive-descent parser for the supported shell language (SG-G1-1).
//! Features outside the subset are refused here, before any of the script runs
//! (SG-G1-2, SG-ERR-1); malformed input is a syntax error (SG-ERR-2).

use crate::ast::*;
use std::cell::RefCell;
use std::rc::Rc;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    /// SG-ERR-1: the named feature is outside the supported subset.
    Unsupported(String),
    /// SG-ERR-2: what was wrong and the line it was found on.
    Syntax(String, usize),
}

#[derive(Debug, Clone)]
enum Tok {
    /// A word, its raw source text, and whether any part was quoted.
    Word(Word, String, bool),
    IoNum(i32),
    Op(&'static str),
    Newline,
    Eof,
}

const OPS: &[&str] = &[
    ";;&", "<<<", "<<-", "&>>", ";;", ";&", "&&", "||", "|&", "<<", ">>", ">&", "<&", "&>", ">|",
    "<>", ";", "&", "|", "(", ")", "<", ">",
];

const KEYWORDS: &[&str] = &[
    "if", "then", "elif", "else", "fi", "do", "done", "case", "esac", "while", "until", "for",
    "in", "function", "{", "}", "!", "[[", "]]", "select", "coproc",
];

struct Pending {
    delim: String,
    strip_tabs: bool,
    quoted: bool,
    body: Rc<RefCell<Word>>,
}

pub struct Parser {
    s: Vec<char>,
    i: usize,
    line: usize,
    pending: Vec<Pending>,
}

type R<T> = Result<T, ParseError>;

fn unsupported<T>(what: &str) -> R<T> {
    Err(ParseError::Unsupported(what.to_string()))
}

pub fn parse_script(src: &str) -> R<Cmd> {
    let mut p = Parser::new(src);
    let list = p.parse_list(&[], &[])?;
    match p.next()? {
        Tok::Eof => {}
        Tok::Op(op) => return p.syntax(&format!("unexpected `{op}`")),
        Tok::Word(_, raw, _) => return p.syntax(&format!("unexpected `{raw}`")),
        _ => return p.syntax("unexpected token"),
    }
    if !p.pending.is_empty() {
        return unsupported("here-document without terminator");
    }
    Ok(list)
}

/// Parses text in which only `$…`, `` `…` `` and backslash before `$`, `` ` ``, `\` (and `"`
/// when `dq`) are special: here-document bodies, `$((…))` and `${…}` operands.
pub fn parse_expansion_text(src: &str, dq: bool) -> R<Word> {
    let mut p = Parser::new(src);
    let mut w = Word::new();
    while p.i < p.s.len() {
        let c = p.s[p.i];
        match c {
            '\\' if p.i + 1 < p.s.len()
                && (matches!(p.s[p.i + 1], '$' | '`' | '\\' | '\n')
                    || (dq && p.s[p.i + 1] == '"')) =>
            {
                if p.s[p.i + 1] != '\n' {
                    push_quoted(&mut w, p.s[p.i + 1]);
                }
                p.i += 2;
            }
            '$' => p.parse_dollar(&mut w, true)?,
            '`' => p.parse_backtick(&mut w, true)?,
            _ => {
                if c == '\n' {
                    p.line += 1;
                }
                push_quoted(&mut w, c);
                p.i += 1;
            }
        }
    }
    Ok(w)
}

fn push_lit(w: &mut Word, c: char) {
    if let Some(Part::Lit(s)) = w.last_mut() {
        s.push(c);
    } else {
        w.push(Part::Lit(c.to_string()));
    }
}

fn push_quoted(w: &mut Word, c: char) {
    if let Some(Part::Quoted(s)) = w.last_mut() {
        s.push(c);
    } else {
        w.push(Part::Quoted(c.to_string()));
    }
}

fn is_name_start(c: char) -> bool {
    c == '_' || c.is_ascii_alphabetic()
}
fn is_name_char(c: char) -> bool {
    c == '_' || c.is_ascii_alphanumeric()
}
pub fn is_name(s: &str) -> bool {
    let mut it = s.chars();
    matches!(it.next(), Some(c) if is_name_start(c)) && it.all(is_name_char)
}

fn is_meta(c: char) -> bool {
    matches!(
        c,
        ' ' | '\t' | '\n' | ';' | '&' | '|' | '<' | '>' | '(' | ')'
    )
}

impl Parser {
    fn new(src: &str) -> Parser {
        Parser {
            s: src.chars().collect(),
            i: 0,
            line: 1,
            pending: Vec::new(),
        }
    }

    fn syntax<T>(&self, what: &str) -> R<T> {
        Err(ParseError::Syntax(what.to_string(), self.line))
    }

    fn peek_char(&self, off: usize) -> Option<char> {
        self.s.get(self.i + off).copied()
    }

    fn skip_blanks(&mut self) {
        loop {
            match self.peek_char(0) {
                Some(' ') | Some('\t') => self.i += 1,
                Some('\\') if self.peek_char(1) == Some('\n') => {
                    self.i += 2;
                    self.line += 1;
                }
                Some('#') => {
                    while let Some(c) = self.peek_char(0) {
                        if c == '\n' {
                            break;
                        }
                        self.i += 1;
                    }
                }
                _ => break,
            }
        }
    }

    fn peek(&mut self) -> R<Tok> {
        let (i, line) = (self.i, self.line);
        let t = self.next();
        self.i = i;
        self.line = line;
        t
    }

    fn next(&mut self) -> R<Tok> {
        self.skip_blanks();
        let c = match self.peek_char(0) {
            None => return Ok(Tok::Eof),
            Some(c) => c,
        };
        if c == '\n' {
            self.i += 1;
            self.line += 1;
            return Ok(Tok::Newline);
        }
        if (c == '<' || c == '>') && self.peek_char(1) == Some('(') {
            return unsupported("process substitution");
        }
        if is_meta(c) {
            for op in OPS {
                let n = op.chars().count();
                if self.s[self.i..].iter().take(n).copied().eq(op.chars()) {
                    self.i += n;
                    return Ok(Tok::Op(op));
                }
            }
        }
        // An IO number: digits directly followed by `<` or `>`.
        if c.is_ascii_digit() {
            let mut j = self.i;
            while j < self.s.len() && self.s[j].is_ascii_digit() {
                j += 1;
            }
            if j < self.s.len() && (self.s[j] == '<' || self.s[j] == '>') {
                let n: i32 = self.s[self.i..j]
                    .iter()
                    .collect::<String>()
                    .parse()
                    .unwrap_or(99);
                self.i = j;
                return Ok(Tok::IoNum(n));
            }
        }
        let start = self.i;
        let (w, quoted) = self.read_word(false)?;
        let raw: String = self.s[start..self.i].iter().collect();
        Ok(Tok::Word(w, raw, quoted))
    }

    /// Reads one word. `regex` keeps `(`, `)` and `|` as literal text (the `=~` operand).
    fn read_word(&mut self, regex: bool) -> R<(Word, bool)> {
        let mut w = Word::new();
        let mut quoted = false;
        let start = self.i;
        let mut depth = 0usize;
        while let Some(c) = self.peek_char(0) {
            if regex {
                match c {
                    ' ' | '\t' | '\n' if depth == 0 => break,
                    '(' => {
                        depth += 1;
                        push_lit(&mut w, c);
                        self.i += 1;
                        continue;
                    }
                    ')' if depth > 0 => {
                        depth -= 1;
                        push_lit(&mut w, c);
                        self.i += 1;
                        continue;
                    }
                    ')' => break,
                    '|' => {
                        push_lit(&mut w, c);
                        self.i += 1;
                        continue;
                    }
                    '<' | '>' | '&' | ';' if depth == 0 => break,
                    '<' | '>' | '&' | ';' | ' ' | '\t' => {
                        push_lit(&mut w, c);
                        self.i += 1;
                        continue;
                    }
                    _ => {}
                }
            } else if is_meta(c) {
                break;
            }
            match c {
                '\\' => {
                    quoted = true;
                    match self.peek_char(1) {
                        Some('\n') => {
                            self.i += 2;
                            self.line += 1;
                        }
                        Some(n) => {
                            if regex {
                                push_lit(&mut w, '\\');
                                push_lit(&mut w, n);
                            } else {
                                push_quoted(&mut w, n);
                            }
                            self.i += 2;
                        }
                        None => {
                            self.i += 1;
                        }
                    }
                }
                '\'' => {
                    quoted = true;
                    self.i += 1;
                    let mut s = String::new();
                    loop {
                        match self.peek_char(0) {
                            None => return self.syntax("unterminated single quote"),
                            Some('\'') => {
                                self.i += 1;
                                break;
                            }
                            Some(ch) => {
                                if ch == '\n' {
                                    self.line += 1;
                                }
                                s.push(ch);
                                self.i += 1;
                            }
                        }
                    }
                    w.push(Part::Quoted(s));
                }
                '"' => {
                    quoted = true;
                    self.i += 1;
                    self.parse_dq(&mut w)?;
                }
                '$' => {
                    if self.peek_char(1) == Some('\'') {
                        quoted = true;
                        self.i += 2;
                        let s = self.ansi_c()?;
                        w.push(Part::Quoted(s));
                    } else if self.peek_char(1) == Some('"') {
                        quoted = true;
                        self.i += 2;
                        self.parse_dq(&mut w)?;
                    } else {
                        self.parse_dollar(&mut w, false)?;
                    }
                }
                '`' => self.parse_backtick(&mut w, false)?,
                '~' if self.i == start
                    && (matches!(self.peek_char(1), None | Some('/') | Some(':'))
                        || self.peek_char(1).is_some_and(is_meta)) =>
                {
                    self.i += 1;
                    w.push(Part::Tilde);
                }
                '?' | '*' | '+' | '@' | '!' if self.peek_char(1) == Some('(') && !regex => {
                    return unsupported("extended globbing");
                }
                '=' if self.peek_char(1) == Some('(') && !regex => {
                    let so_far: String = self.s[start..self.i].iter().collect();
                    if is_name(&so_far)
                        || so_far.ends_with('+') && is_name(&so_far[..so_far.len() - 1])
                    {
                        return unsupported("arrays");
                    }
                    push_lit(&mut w, c);
                    self.i += 1;
                }
                _ => {
                    if c == '\n' {
                        self.line += 1;
                    }
                    push_lit(&mut w, c);
                    self.i += 1;
                }
            }
        }
        if !regex {
            check_brace_expansion(&w)?;
            // `name[i]=…` is an array element assignment.
            if let Some(Part::Lit(s)) = w.first() {
                if let Some(b) = s.find('[') {
                    if is_name(&s[..b]) && s[b..].contains("]=") {
                        return unsupported("arrays");
                    }
                }
            }
        }
        Ok((w, quoted))
    }

    fn ansi_c(&mut self) -> R<String> {
        let mut s = String::new();
        loop {
            let c = match self.peek_char(0) {
                None => return self.syntax("unterminated $'"),
                Some(c) => c,
            };
            self.i += 1;
            match c {
                '\'' => break,
                '\\' => {
                    let n = self.peek_char(0).unwrap_or('\\');
                    self.i += 1;
                    match n {
                        'n' => s.push('\n'),
                        't' => s.push('\t'),
                        'r' => s.push('\r'),
                        'a' => s.push('\x07'),
                        'b' => s.push('\x08'),
                        'e' | 'E' => s.push('\x1b'),
                        'f' => s.push('\x0c'),
                        'v' => s.push('\x0b'),
                        '0'..='7' => {
                            let mut v = n.to_digit(8).unwrap_or(0);
                            for _ in 0..2 {
                                match self.peek_char(0).and_then(|d| d.to_digit(8)) {
                                    Some(d) => {
                                        v = v * 8 + d;
                                        self.i += 1;
                                    }
                                    None => break,
                                }
                            }
                            s.push(char::from_u32(v).unwrap_or('?'));
                        }
                        'x' => {
                            let mut v = 0;
                            for _ in 0..2 {
                                match self.peek_char(0).and_then(|d| d.to_digit(16)) {
                                    Some(d) => {
                                        v = v * 16 + d;
                                        self.i += 1;
                                    }
                                    None => break,
                                }
                            }
                            s.push(char::from_u32(v).unwrap_or('?'));
                        }
                        other => s.push(other),
                    }
                }
                other => s.push(other),
            }
        }
        Ok(s)
    }

    /// After an opening `"`: reads to the closing quote.
    fn parse_dq(&mut self, w: &mut Word) -> R<()> {
        let before = w.len();
        loop {
            let c = match self.peek_char(0) {
                None => return self.syntax("unterminated double quote"),
                Some(c) => c,
            };
            match c {
                '"' => {
                    self.i += 1;
                    // An empty "" still makes a (quoted) word; "$@" with no parameters makes none.
                    if w.len() == before {
                        w.push(Part::Quoted(String::new()));
                    }
                    return Ok(());
                }
                '\\' => {
                    match self.peek_char(1) {
                        Some(n @ ('$' | '`' | '"' | '\\')) => push_quoted(w, n),
                        Some('\n') => self.line += 1,
                        Some(n) => {
                            push_quoted(w, '\\');
                            push_quoted(w, n);
                        }
                        None => return self.syntax("unterminated double quote"),
                    }
                    self.i += 2;
                }
                '$' => self.parse_dollar(w, true)?,
                '`' => self.parse_backtick(w, true)?,
                _ => {
                    if c == '\n' {
                        self.line += 1;
                    }
                    push_quoted(w, c);
                    self.i += 1;
                }
            }
        }
    }

    fn parse_backtick(&mut self, w: &mut Word, quoted: bool) -> R<()> {
        self.i += 1;
        let mut raw = String::new();
        loop {
            match self.peek_char(0) {
                None => return self.syntax("unterminated backquote"),
                Some('`') => {
                    self.i += 1;
                    break;
                }
                Some('\\') if matches!(self.peek_char(1), Some('`' | '$' | '\\')) => {
                    raw.push(self.s[self.i + 1]);
                    self.i += 2;
                }
                Some(c) => {
                    if c == '\n' {
                        self.line += 1;
                    }
                    raw.push(c);
                    self.i += 1;
                }
            }
        }
        let cmd = parse_script(&raw)?;
        w.push(Part::CmdSub(Rc::new(cmd), quoted));
        Ok(())
    }

    /// At a `$`.
    fn parse_dollar(&mut self, w: &mut Word, quoted: bool) -> R<()> {
        let n = self.peek_char(1);
        match n {
            Some('(') if self.peek_char(2) == Some('(') => {
                // $(( … )): find the matching `))`.
                let mut j = self.i + 3;
                let mut depth = 0i32;
                while j < self.s.len() {
                    match self.s[j] {
                        '(' => depth += 1,
                        ')' if depth > 0 => depth -= 1,
                        ')' if depth == 0 && self.s.get(j + 1) == Some(&')') => break,
                        _ => {}
                    }
                    j += 1;
                }
                if j >= self.s.len() {
                    return self.syntax("unterminated $((");
                }
                let raw: String = self.s[self.i + 3..j].iter().collect();
                self.i = j + 2;
                let inner = parse_expansion_text(&raw, false)?;
                w.push(Part::Arith(inner, quoted));
            }
            Some('(') => {
                self.i += 2;
                let cmd = self.parse_list(&[], &[")"])?;
                match self.next()? {
                    Tok::Op(")") => {}
                    _ => return self.syntax("expected `)` to close `$(`"),
                }
                w.push(Part::CmdSub(Rc::new(cmd), quoted));
            }
            Some('{') => {
                self.i += 2;
                let p = self.parse_braced_param()?;
                w.push(Part::Param(Box::new(p), quoted));
            }
            Some(c) if is_name_start(c) => {
                self.i += 1;
                let mut name = String::new();
                while let Some(c) = self.peek_char(0) {
                    if !is_name_char(c) {
                        break;
                    }
                    name.push(c);
                    self.i += 1;
                }
                w.push(Part::Param(
                    Box::new(Param {
                        name,
                        op: ParamOp::Plain,
                    }),
                    quoted,
                ));
            }
            Some(c)
                if c.is_ascii_digit() || matches!(c, '@' | '*' | '#' | '?' | '$' | '!' | '-') =>
            {
                if c == '!' {
                    return unsupported("background jobs (&)");
                }
                self.i += 2;
                w.push(Part::Param(
                    Box::new(Param {
                        name: c.to_string(),
                        op: ParamOp::Plain,
                    }),
                    quoted,
                ));
            }
            _ => {
                self.i += 1;
                if quoted {
                    push_quoted(w, '$');
                } else {
                    push_lit(w, '$');
                }
            }
        }
        Ok(())
    }

    /// After `${`.
    fn parse_braced_param(&mut self) -> R<Param> {
        let c = self.peek_char(0);
        if c == Some('!') {
            return unsupported("indirect expansion");
        }
        let mut len = false;
        if c == Some('#') {
            let n = self.peek_char(1);
            if n.is_some_and(|n| {
                is_name_start(n) || n.is_ascii_digit() || matches!(n, '@' | '*' | '#' | '?')
            }) && n != Some('}')
            {
                len = true;
                self.i += 1;
            }
        }
        let mut name = String::new();
        match self.peek_char(0) {
            Some(c) if is_name_start(c) => {
                while let Some(c) = self.peek_char(0) {
                    if !is_name_char(c) {
                        break;
                    }
                    name.push(c);
                    self.i += 1;
                }
            }
            Some(c) if c.is_ascii_digit() => {
                while let Some(c) = self.peek_char(0) {
                    if !c.is_ascii_digit() {
                        break;
                    }
                    name.push(c);
                    self.i += 1;
                }
            }
            Some(c) if matches!(c, '@' | '*' | '#' | '?' | '$' | '-') => {
                name.push(c);
                self.i += 1;
            }
            _ => return self.syntax("bad substitution"),
        }
        if self.peek_char(0) == Some('[') {
            return unsupported("arrays");
        }
        if len {
            if self.peek_char(0) != Some('}') {
                return self.syntax("bad substitution");
            }
            self.i += 1;
            return Ok(Param {
                name,
                op: ParamOp::Len,
            });
        }
        let c = match self.peek_char(0) {
            Some(c) => c,
            None => return self.syntax("unterminated ${"),
        };
        let op = match c {
            '}' => {
                self.i += 1;
                ParamOp::Plain
            }
            ':' if matches!(self.peek_char(1), Some('-' | '=' | '+' | '?')) => {
                let k = self.s[self.i + 1];
                self.i += 2;
                let w = self.brace_word(&['}'])?;
                self.i += 1;
                mk_default(k, true, w)
            }
            '-' | '=' | '+' | '?' => {
                self.i += 1;
                let w = self.brace_word(&['}'])?;
                self.i += 1;
                mk_default(c, false, w)
            }
            ':' => {
                self.i += 1;
                let off = self.brace_word(&[':', '}'])?;
                let len = if self.peek_char(0) == Some(':') {
                    self.i += 1;
                    Some(self.brace_word(&['}'])?)
                } else {
                    None
                };
                self.i += 1;
                ParamOp::Substr { off, len }
            }
            '#' | '%' => {
                self.i += 1;
                let longest = self.peek_char(0) == Some(c);
                if longest {
                    self.i += 1;
                }
                let pat = self.brace_word(&['}'])?;
                self.i += 1;
                if c == '#' {
                    ParamOp::TrimPrefix { longest, pat }
                } else {
                    ParamOp::TrimSuffix { longest, pat }
                }
            }
            '/' => {
                self.i += 1;
                let mut all = false;
                let mut anchor = None;
                match self.peek_char(0) {
                    Some('/') => {
                        all = true;
                        self.i += 1;
                    }
                    Some(a @ ('#' | '%')) => {
                        anchor = Some(a);
                        self.i += 1;
                    }
                    _ => {}
                }
                let pat = self.brace_word(&['/', '}'])?;
                let rep = if self.peek_char(0) == Some('/') {
                    self.i += 1;
                    self.brace_word(&['}'])?
                } else {
                    Word::new()
                };
                self.i += 1;
                ParamOp::Replace {
                    all,
                    anchor,
                    pat,
                    rep,
                }
            }
            '^' | ',' => {
                self.i += 1;
                let all = self.peek_char(0) == Some(c);
                if all {
                    self.i += 1;
                }
                if self.peek_char(0) != Some('}') {
                    return unsupported("case-modification pattern");
                }
                self.i += 1;
                if c == '^' {
                    ParamOp::Upper { all }
                } else {
                    ParamOp::Lower { all }
                }
            }
            '@' => return unsupported("parameter transformation"),
            _ => return self.syntax("bad substitution"),
        };
        Ok(Param { name, op })
    }

    /// Reads a word inside `${…}` up to an unquoted stop character (left unconsumed).
    fn brace_word(&mut self, stops: &[char]) -> R<Word> {
        let mut w = Word::new();
        let mut depth = 0i32;
        loop {
            let c = match self.peek_char(0) {
                None => return self.syntax("unterminated ${"),
                Some(c) => c,
            };
            if depth == 0 && stops.contains(&c) {
                break;
            }
            match c {
                '\\' => {
                    if let Some(n) = self.peek_char(1) {
                        push_quoted(&mut w, n);
                    }
                    self.i += 2;
                }
                '\'' => {
                    self.i += 1;
                    let mut s = String::new();
                    while let Some(ch) = self.peek_char(0) {
                        self.i += 1;
                        if ch == '\'' {
                            break;
                        }
                        s.push(ch);
                    }
                    w.push(Part::Quoted(s));
                }
                '"' => {
                    self.i += 1;
                    self.parse_dq(&mut w)?;
                }
                '$' => self.parse_dollar(&mut w, false)?,
                '`' => self.parse_backtick(&mut w, false)?,
                _ => {
                    if c == '{' {
                        depth += 1;
                    } else if c == '}' {
                        depth -= 1;
                    }
                    if c == '\n' {
                        self.line += 1;
                    }
                    push_lit(&mut w, c);
                    self.i += 1;
                }
            }
        }
        Ok(w)
    }

    fn read_heredocs(&mut self) -> R<()> {
        let pending = std::mem::take(&mut self.pending);
        for p in pending {
            let mut body = String::new();
            loop {
                if self.i >= self.s.len() {
                    return unsupported("here-document without terminator");
                }
                let mut line = String::new();
                while self.i < self.s.len() && self.s[self.i] != '\n' {
                    line.push(self.s[self.i]);
                    self.i += 1;
                }
                if self.i < self.s.len() {
                    self.i += 1;
                }
                self.line += 1;
                let check = if p.strip_tabs {
                    line.trim_start_matches('\t').to_string()
                } else {
                    line.clone()
                };
                if check == p.delim {
                    break;
                }
                body.push_str(&check);
                body.push('\n');
            }
            let w = if p.quoted {
                vec![Part::Quoted(body)]
            } else {
                parse_expansion_text(&body, false)?
            };
            *p.body.borrow_mut() = w;
        }
        Ok(())
    }

    fn is_kw(tok: &Tok, kw: &str) -> bool {
        matches!(tok, Tok::Word(_, raw, false) if raw == kw)
    }

    fn skip_newlines(&mut self) -> R<()> {
        while let Tok::Newline = self.peek()? {
            self.next()?;
            self.read_heredocs()?;
        }
        Ok(())
    }

    fn expect_kw(&mut self, kw: &str) -> R<()> {
        self.skip_newlines()?;
        let t = self.next()?;
        if Self::is_kw(&t, kw) {
            Ok(())
        } else {
            self.syntax(&format!("expected `{kw}`"))
        }
    }

    /// A list ends at EOF, at one of the keywords `kws`, or at one of the operators `ops`.
    fn parse_list(&mut self, kws: &[&str], ops: &[&str]) -> R<Cmd> {
        let mut items = Vec::new();
        loop {
            self.skip_newlines()?;
            let t = self.peek()?;
            match &t {
                Tok::Eof => break,
                Tok::Op(op) if ops.contains(op) => break,
                Tok::Op(";;") | Tok::Op(")") => break,
                Tok::Word(_, raw, false) if kws.contains(&raw.as_str()) => break,
                Tok::Word(_, raw, false)
                    if matches!(
                        raw.as_str(),
                        "then" | "elif" | "else" | "fi" | "do" | "done" | "esac" | "}" | "in"
                    ) =>
                {
                    break
                }
                _ => {}
            }
            let cmd = self.parse_and_or()?;
            items.push(cmd);
            match self.peek()? {
                Tok::Op(";") => {
                    self.next()?;
                }
                Tok::Op("&") => return unsupported("background jobs (&)"),
                Tok::Newline => {
                    self.next()?;
                    self.read_heredocs()?;
                }
                _ => break,
            }
        }
        Ok(Cmd::List(items))
    }

    fn parse_and_or(&mut self) -> R<Cmd> {
        let mut left = self.parse_pipeline()?;
        loop {
            match self.peek()? {
                Tok::Op("&&") => {
                    self.next()?;
                    self.skip_newlines()?;
                    let right = self.parse_pipeline()?;
                    left = Cmd::And(Box::new(left), Box::new(right));
                }
                Tok::Op("||") => {
                    self.next()?;
                    self.skip_newlines()?;
                    let right = self.parse_pipeline()?;
                    left = Cmd::Or(Box::new(left), Box::new(right));
                }
                _ => return Ok(left),
            }
        }
    }

    fn parse_pipeline(&mut self) -> R<Cmd> {
        let mut neg = false;
        if Self::is_kw(&self.peek()?, "!") {
            self.next()?;
            neg = true;
        }
        let mut stages = vec![self.parse_command()?];
        loop {
            match self.peek()? {
                Tok::Op("|") => {
                    self.next()?;
                    self.skip_newlines()?;
                    stages.push(self.parse_command()?);
                }
                Tok::Op("|&") => return unsupported("pipe of standard error (|&)"),
                _ => break,
            }
        }
        if stages.len() == 1 && !neg {
            Ok(stages.pop().unwrap())
        } else {
            Ok(Cmd::Pipeline { neg, stages })
        }
    }

    fn parse_command(&mut self) -> R<Cmd> {
        let t = self.peek()?;
        let cmd = match &t {
            Tok::Word(_, raw, false) => match raw.as_str() {
                "if" => self.parse_if()?,
                "while" | "until" => self.parse_loop(raw == "until")?,
                "for" => self.parse_for()?,
                "case" => self.parse_case()?,
                "{" => {
                    self.next()?;
                    let body = self.parse_list(&["}"], &[])?;
                    self.expect_kw("}")?;
                    Cmd::Group(Box::new(body))
                }
                "[[" => {
                    self.next()?;
                    self.parse_cond()?
                }
                "function" => {
                    self.next()?;
                    let name = match self.next()? {
                        Tok::Word(_, n, false) if is_func_name(&n) => n,
                        _ => return self.syntax("expected a function name"),
                    };
                    if let Tok::Op("(") = self.peek()? {
                        self.next()?;
                        match self.next()? {
                            Tok::Op(")") => {}
                            _ => return self.syntax("expected `)`"),
                        }
                    }
                    self.skip_newlines()?;
                    let body = self.parse_command()?;
                    return Ok(Cmd::Func {
                        name,
                        body: Rc::new(body),
                    });
                }
                "select" => return unsupported("select"),
                "coproc" => return unsupported("coproc"),
                "then" | "elif" | "else" | "fi" | "do" | "done" | "esac" | "}" | "in" | "]]" => {
                    return self.syntax(&format!("unexpected `{raw}`"))
                }
                _ => return self.parse_simple(),
            },
            Tok::Op("(") => {
                self.next()?;
                if self.peek_char(0) == Some('(') {
                    // `((expr))` — an arithmetic command.
                    self.i += 1;
                    let mut j = self.i;
                    let mut depth = 0i32;
                    while j < self.s.len() {
                        match self.s[j] {
                            '(' => depth += 1,
                            ')' if depth > 0 => depth -= 1,
                            ')' if self.s.get(j + 1) == Some(&')') => break,
                            _ => {}
                        }
                        j += 1;
                    }
                    if j >= self.s.len() {
                        return self.syntax("unterminated ((");
                    }
                    let raw: String = self.s[self.i..j].iter().collect();
                    self.i = j + 2;
                    Cmd::Arith(parse_expansion_text(&raw, false)?)
                } else {
                    let body = self.parse_list(&[], &[")"])?;
                    match self.next()? {
                        Tok::Op(")") => {}
                        _ => return self.syntax("expected `)`"),
                    }
                    Cmd::Subshell(Box::new(body))
                }
            }
            Tok::Op(op)
                if matches!(
                    *op,
                    "<" | ">"
                        | ">>"
                        | "<<"
                        | "<<-"
                        | "<<<"
                        | ">&"
                        | "<&"
                        | "&>"
                        | "&>>"
                        | ">|"
                        | "<>"
                ) =>
            {
                return self.parse_simple()
            }
            Tok::IoNum(_) => return self.parse_simple(),
            Tok::Op(op) => return self.syntax(&format!("unexpected `{op}`")),
            Tok::Newline | Tok::Eof => return self.syntax("unexpected end of command"),
            Tok::Word(..) => return self.parse_simple(),
        };
        // Redirections after a compound command.
        let mut redirs = Vec::new();
        loop {
            match self.peek()? {
                Tok::IoNum(_) => {
                    let r = self.parse_redir()?;
                    redirs.push(r);
                }
                Tok::Op(
                    "<" | ">" | ">>" | "<<" | "<<-" | "<<<" | ">&" | "<&" | "&>" | "&>>" | ">|"
                    | "<>",
                ) => {
                    let r = self.parse_redir()?;
                    redirs.push(r);
                }
                _ => break,
            }
        }
        if redirs.is_empty() {
            Ok(cmd)
        } else {
            Ok(Cmd::Redirected(Box::new(cmd), redirs))
        }
    }

    fn parse_redir(&mut self) -> R<Redir> {
        let mut fd = None;
        let mut t = self.next()?;
        if let Tok::IoNum(n) = t {
            if n > 2 {
                return unsupported("redirection to file descriptor N");
            }
            fd = Some(n);
            t = self.next()?;
        }
        let op = match t {
            Tok::Op(op) => op,
            _ => return self.syntax("expected a redirection"),
        };
        if op == "<>" {
            return unsupported("read-write redirection (<>)");
        }
        if op == "<<" || op == "<<-" {
            let (delim_w, raw, quoted) = match self.next()? {
                Tok::Word(w, raw, q) => (w, raw, q),
                _ => return self.syntax("expected a here-document delimiter"),
            };
            let delim: String = if quoted {
                delim_w
                    .iter()
                    .map(|p| match p {
                        Part::Lit(s) | Part::Quoted(s) => s.clone(),
                        _ => String::new(),
                    })
                    .collect()
            } else {
                raw
            };
            let body = Rc::new(RefCell::new(Word::new()));
            self.pending.push(Pending {
                delim,
                strip_tabs: op == "<<-",
                quoted,
                body: body.clone(),
            });
            return Ok(Redir {
                fd: fd.unwrap_or(0),
                op: RedirOp::Heredoc(body),
                target: Word::new(),
            });
        }
        let target = match self.next()? {
            Tok::Word(w, _, _) => w,
            _ => return self.syntax("expected a redirection target"),
        };
        let (fd, op) = match op {
            "<" => (fd.unwrap_or(0), RedirOp::In),
            ">" | ">|" => (fd.unwrap_or(1), RedirOp::Out),
            ">>" => (fd.unwrap_or(1), RedirOp::Append),
            ">&" => (fd.unwrap_or(1), RedirOp::DupOut),
            "<&" => (fd.unwrap_or(0), RedirOp::DupIn),
            "<<<" => (fd.unwrap_or(0), RedirOp::HereString),
            "&>" => (1, RedirOp::OutErr),
            "&>>" => (1, RedirOp::AppendErr),
            _ => return self.syntax("unknown redirection"),
        };
        if matches!(op, RedirOp::DupOut | RedirOp::DupIn) {
            if let [Part::Lit(s)] = target.as_slice() {
                if s != "-" && s.parse::<i32>().map(|n| n > 2).unwrap_or(false) {
                    return unsupported("redirection to file descriptor N");
                }
            }
        }
        Ok(Redir { fd, op, target })
    }

    fn parse_simple(&mut self) -> R<Cmd> {
        let line = self.line;
        let mut assigns = Vec::new();
        let mut words: Vec<Word> = Vec::new();
        let mut redirs = Vec::new();
        loop {
            match self.peek()? {
                Tok::IoNum(_) => redirs.push(self.parse_redir()?),
                Tok::Op(
                    "<" | ">" | ">>" | "<<" | "<<-" | "<<<" | ">&" | "<&" | "&>" | "&>>" | ">|"
                    | "<>",
                ) => redirs.push(self.parse_redir()?),
                Tok::Op("(") if words.len() == 1 && assigns.is_empty() && redirs.is_empty() => {
                    // A function definition `name() …`.
                    let name = word_text(&words[0]);
                    if !is_func_name(&name) {
                        return self.syntax("bad function name");
                    }
                    self.next()?;
                    match self.next()? {
                        Tok::Op(")") => {}
                        _ => return self.syntax("expected `)` in function definition"),
                    }
                    self.skip_newlines()?;
                    let body = self.parse_command()?;
                    return Ok(Cmd::Func {
                        name,
                        body: Rc::new(body),
                    });
                }
                Tok::Word(w, raw, _) => {
                    self.next()?;
                    if words.is_empty() {
                        if let Some(eq) = raw.find('=') {
                            let name = &raw[..eq];
                            let name = name.strip_suffix('+').unwrap_or(name);
                            if is_name(name)
                                && matches!(w.first(), Some(Part::Lit(s)) if s.starts_with(&raw[..=eq]))
                            {
                                if raw[..eq].ends_with('+') {
                                    // name+=value
                                    let value = strip_prefix_word(&w, eq + 1);
                                    assigns.push((format!("{name}+"), value));
                                } else {
                                    let value = strip_prefix_word(&w, eq + 1);
                                    assigns.push((name.to_string(), value));
                                }
                                continue;
                            }
                        }
                    }
                    words.push(w);
                    // The operand of `=~` inside `[[` is not reached here; `[[` is parsed apart.
                }
                _ => break,
            }
        }
        if words.is_empty() && assigns.is_empty() && redirs.is_empty() {
            return self.syntax("expected a command");
        }
        Ok(Cmd::Simple {
            assigns,
            words,
            redirs,
            line,
        })
    }

    fn parse_if(&mut self) -> R<Cmd> {
        self.next()?; // if
        let mut arms = Vec::new();
        let cond = self.parse_list(&["then"], &[])?;
        self.expect_kw("then")?;
        let body = self.parse_list(&["elif", "else", "fi"], &[])?;
        arms.push((cond, body));
        let mut els = None;
        loop {
            self.skip_newlines()?;
            let t = self.next()?;
            if Self::is_kw(&t, "elif") {
                let c = self.parse_list(&["then"], &[])?;
                self.expect_kw("then")?;
                let b = self.parse_list(&["elif", "else", "fi"], &[])?;
                arms.push((c, b));
            } else if Self::is_kw(&t, "else") {
                els = Some(Box::new(self.parse_list(&["fi"], &[])?));
                self.expect_kw("fi")?;
                break;
            } else if Self::is_kw(&t, "fi") {
                break;
            } else {
                return self.syntax("expected `fi`");
            }
        }
        Ok(Cmd::If { arms, els })
    }

    fn parse_loop(&mut self, until: bool) -> R<Cmd> {
        self.next()?;
        let cond = self.parse_list(&["do"], &[])?;
        self.expect_kw("do")?;
        let body = self.parse_list(&["done"], &[])?;
        self.expect_kw("done")?;
        Ok(Cmd::Loop {
            until,
            cond: Box::new(cond),
            body: Box::new(body),
        })
    }

    fn parse_for(&mut self) -> R<Cmd> {
        self.next()?; // for
        self.skip_blanks();
        if self.peek_char(0) == Some('(') && self.peek_char(1) == Some('(') {
            return unsupported("arithmetic for loop");
        }
        let var = match self.next()? {
            Tok::Word(_, raw, false) if is_name(&raw) => raw,
            _ => return self.syntax("expected a variable name after `for`"),
        };
        // Optional `in words`.
        let mut words = None;
        while let Tok::Newline = self.peek()? {
            self.next()?;
            self.read_heredocs()?;
        }
        let t = self.peek()?;
        if Self::is_kw(&t, "in") {
            self.next()?;
            let mut list = Vec::new();
            loop {
                match self.peek()? {
                    Tok::Word(w, _, _) => {
                        self.next()?;
                        list.push(w);
                    }
                    Tok::Op(";") | Tok::Newline => {
                        self.next()?;
                        self.read_heredocs()?;
                        break;
                    }
                    _ => return self.syntax("expected `do`"),
                }
            }
            words = Some(list);
        } else if let Tok::Op(";") = t {
            self.next()?;
        }
        self.expect_kw("do")?;
        let body = self.parse_list(&["done"], &[])?;
        self.expect_kw("done")?;
        Ok(Cmd::For {
            var,
            words,
            body: Box::new(body),
        })
    }

    fn parse_case(&mut self) -> R<Cmd> {
        self.next()?; // case
        let word = match self.next()? {
            Tok::Word(w, _, _) => w,
            _ => return self.syntax("expected a word after `case`"),
        };
        self.expect_kw("in")?;
        let mut arms = Vec::new();
        loop {
            self.skip_newlines()?;
            let t = self.peek()?;
            if Self::is_kw(&t, "esac") {
                self.next()?;
                break;
            }
            if let Tok::Op("(") = t {
                self.next()?;
            }
            let mut pats = Vec::new();
            loop {
                match self.next()? {
                    Tok::Word(w, _, _) => pats.push(w),
                    _ => return self.syntax("expected a case pattern"),
                }
                match self.next()? {
                    Tok::Op("|") => continue,
                    Tok::Op(")") => break,
                    _ => return self.syntax("expected `)` after a case pattern"),
                }
            }
            let body = self.parse_list(&["esac"], &[";;", ";&", ";;&"])?;
            arms.push((pats, body));
            self.skip_newlines()?;
            match self.peek()? {
                Tok::Op(";;") => {
                    self.next()?;
                }
                Tok::Op(";&") | Tok::Op(";;&") => return unsupported("case fall-through"),
                t if Self::is_kw(&t, "esac") => {}
                _ => return self.syntax("expected `;;` or `esac`"),
            }
        }
        Ok(Cmd::Case { word, arms })
    }

    /// After `[[`: tokens up to `]]`.
    fn parse_cond(&mut self) -> R<Cmd> {
        let mut toks = Vec::new();
        loop {
            self.skip_blanks();
            match self.peek_char(0) {
                None => return self.syntax("expected `]]`"),
                Some('\n') => {
                    self.i += 1;
                    self.line += 1;
                    continue;
                }
                _ => {}
            }
            let two: String = self.s[self.i..].iter().take(2).collect();
            if two == "&&" || two == "||" {
                self.i += 2;
                toks.push(CondTok::Op(two));
                continue;
            }
            let c = self.s[self.i];
            if matches!(c, '(' | ')' | '<' | '>') {
                self.i += 1;
                toks.push(CondTok::Op(c.to_string()));
                continue;
            }
            let start = self.i;
            let (w, quoted) = self.read_word(false)?;
            let raw: String = self.s[start..self.i].iter().collect();
            if raw.is_empty() {
                return self.syntax("unexpected character in [[ ]]");
            }
            if !quoted && raw == "]]" {
                break;
            }
            if !quoted && raw == "!" {
                toks.push(CondTok::Op("!".into()));
                continue;
            }
            let is_re = !quoted && raw == "=~";
            toks.push(CondTok::Word(w));
            if is_re {
                self.skip_blanks();
                let (rw, _) = self.read_word(true)?;
                toks.push(CondTok::Regex(rw));
            }
        }
        Ok(Cmd::Cond(toks))
    }
}

fn mk_default(k: char, colon: bool, w: Word) -> ParamOp {
    match k {
        '-' => ParamOp::Default { colon, w },
        '=' => ParamOp::Assign { colon, w },
        '+' => ParamOp::Alt { colon, w },
        _ => ParamOp::Error { colon, w },
    }
}

fn is_func_name(s: &str) -> bool {
    !s.is_empty()
        && !KEYWORDS.contains(&s)
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | ':'))
        && !s.chars().next().unwrap().is_ascii_digit()
}

/// The plain text of a word made only of literal parts.
pub fn word_text(w: &Word) -> String {
    w.iter()
        .map(|p| match p {
            Part::Lit(s) | Part::Quoted(s) => s.clone(),
            Part::Tilde => "~".into(),
            _ => String::new(),
        })
        .collect()
}

/// Drops the first `n` characters of a word whose first part is a literal holding them.
fn strip_prefix_word(w: &Word, n: usize) -> Word {
    let mut out = w.clone();
    if let Some(Part::Lit(s)) = out.first_mut() {
        let rest: String = s.chars().skip(n).collect();
        if rest.is_empty() {
            out.remove(0);
        } else {
            *s = rest;
        }
    }
    out
}

/// Refuses `{a,b}` and `{1..3}` in unquoted text (brace expansion).
fn check_brace_expansion(w: &Word) -> R<()> {
    for p in w {
        if let Part::Lit(s) = p {
            let b: Vec<char> = s.chars().collect();
            let mut i = 0;
            while i < b.len() {
                if b[i] == '{' && (i == 0 || b[i - 1] != '$') {
                    let mut j = i + 1;
                    let mut inner = String::new();
                    while j < b.len() && b[j] != '}' && b[j] != '{' {
                        inner.push(b[j]);
                        j += 1;
                    }
                    if j < b.len() && b[j] == '}' && (inner.contains(',') || inner.contains("..")) {
                        return unsupported("brace expansion");
                    }
                }
                i += 1;
            }
        }
    }
    Ok(())
}
