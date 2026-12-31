//! The parsed form of a script (G1, SG-G1-1).

use std::cell::RefCell;
use std::rc::Rc;

/// One piece of a word, before expansion.
#[derive(Debug, Clone)]
pub enum Part {
    /// Unquoted literal text: subject to pathname expansion.
    Lit(String),
    /// Quoted or escaped literal text: never split or globbed.
    Quoted(String),
    /// A parameter expansion; `bool` = inside double quotes.
    Param(Box<Param>, bool),
    /// A command substitution; `bool` = inside double quotes.
    CmdSub(Rc<Cmd>, bool),
    /// An arithmetic expansion over the expanded text; `bool` = inside double quotes.
    Arith(Word, bool),
    /// An unquoted leading `~` (the home folder, `/work`).
    Tilde,
}

pub type Word = Vec<Part>;

#[derive(Debug, Clone)]
pub struct Param {
    pub name: String,
    pub op: ParamOp,
}

#[derive(Debug, Clone)]
pub enum ParamOp {
    Plain,
    Len,
    Default {
        colon: bool,
        w: Word,
    },
    Assign {
        colon: bool,
        w: Word,
    },
    Alt {
        colon: bool,
        w: Word,
    },
    Error {
        colon: bool,
        w: Word,
    },
    TrimPrefix {
        longest: bool,
        pat: Word,
    },
    TrimSuffix {
        longest: bool,
        pat: Word,
    },
    Replace {
        all: bool,
        anchor: Option<char>,
        pat: Word,
        rep: Word,
    },
    Substr {
        off: Word,
        len: Option<Word>,
    },
    Upper {
        all: bool,
    },
    Lower {
        all: bool,
    },
}

#[derive(Debug, Clone)]
pub enum RedirOp {
    In,
    Out,
    Append,
    /// `n>&m`
    DupOut,
    /// `n<&m`
    DupIn,
    /// A here-document; the body is filled in when its line ends.
    Heredoc(Rc<RefCell<Word>>),
    HereString,
    /// `&>`
    OutErr,
    /// `&>>`
    AppendErr,
}

#[derive(Debug, Clone)]
pub struct Redir {
    pub fd: i32,
    pub op: RedirOp,
    pub target: Word,
}

#[derive(Debug, Clone)]
pub enum CondTok {
    Word(Word),
    /// `&&`, `||`, `(`, `)`, `!`, `<`, `>`.
    Op(String),
    /// The right-hand side of `=~`, kept apart so quoted parts stay literal.
    Regex(Word),
}

#[derive(Debug, Clone)]
pub enum Cmd {
    Simple {
        assigns: Vec<(String, Word)>,
        words: Vec<Word>,
        redirs: Vec<Redir>,
        line: usize,
    },
    Pipeline {
        neg: bool,
        stages: Vec<Cmd>,
    },
    And(Box<Cmd>, Box<Cmd>),
    Or(Box<Cmd>, Box<Cmd>),
    List(Vec<Cmd>),
    If {
        arms: Vec<(Cmd, Cmd)>,
        els: Option<Box<Cmd>>,
    },
    Loop {
        until: bool,
        cond: Box<Cmd>,
        body: Box<Cmd>,
    },
    For {
        var: String,
        words: Option<Vec<Word>>,
        body: Box<Cmd>,
    },
    Case {
        word: Word,
        arms: Vec<(Vec<Word>, Cmd)>,
    },
    Group(Box<Cmd>),
    Subshell(Box<Cmd>),
    Func {
        name: String,
        body: Rc<Cmd>,
    },
    Cond(Vec<CondTok>),
    Arith(Word),
    Redirected(Box<Cmd>, Vec<Redir>),
}
