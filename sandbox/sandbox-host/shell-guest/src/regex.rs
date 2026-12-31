//! Regular expressions for `grep`, `sed`, `awk` and `[[ =~ ]]` (SG-G2-5): POSIX basic and
//! extended syntax with the common GNU escapes, matched by greedy backtracking with a step
//! bound per match attempt (SG-ERR-10).

const STEP_LIMIT: u64 = 1_000_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegexError {
    /// SG-ERR-11
    Invalid(String),
    /// SG-ERR-10
    TooComplex,
}

#[derive(Debug, Clone)]
enum Item {
    Ch(char),
    Range(char, char),
    Named(String),
}

#[derive(Debug, Clone)]
enum Node {
    Char(char),
    Any,
    Class(Vec<Item>, bool),
    Start,
    End,
    WordB(bool),
    WordStart,
    WordEnd,
    Group(Box<Node>, usize),
    Concat(Vec<Node>),
    Alt(Vec<Node>),
    Repeat(Box<Node>, u32, Option<u32>),
    Backref(usize),
}

#[derive(Debug, Clone)]
pub struct Regex {
    root: Node,
    pub groups: usize,
    icase: bool,
    anchored: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Match {
    pub start: usize,
    pub end: usize,
    /// Group `i` (1-based in the pattern) is at index `i`; index 0 is the whole match.
    pub groups: Vec<Option<(usize, usize)>>,
}

struct Parser<'a> {
    p: &'a [char],
    i: usize,
    ext: bool,
    groups: usize,
}

impl<'a> Parser<'a> {
    fn err<T>(&self) -> Result<T, RegexError> {
        Err(RegexError::Invalid(self.p.iter().collect()))
    }
    fn at(&self, s: &str) -> bool {
        self.p[self.i..]
            .iter()
            .take(s.chars().count())
            .copied()
            .eq(s.chars())
    }
    fn alt(&mut self, depth: usize) -> Result<Node, RegexError> {
        let mut alts = vec![self.concat(depth)?];
        loop {
            if self.ext && self.at("|") {
                self.i += 1;
            } else if !self.ext && self.at("\\|") {
                self.i += 2;
            } else {
                break;
            }
            alts.push(self.concat(depth)?);
        }
        Ok(if alts.len() == 1 {
            alts.pop().unwrap()
        } else {
            Node::Alt(alts)
        })
    }
    fn concat(&mut self, depth: usize) -> Result<Node, RegexError> {
        let mut items: Vec<Node> = Vec::new();
        let begin = self.i;
        loop {
            if self.i >= self.p.len() {
                break;
            }
            if self.ext && (self.at("|") || (self.at(")") && depth > 0)) {
                break;
            }
            if !self.ext && (self.at("\\|") || (self.at("\\)") && depth > 0)) {
                break;
            }
            let first = self.i == begin;
            let c = self.p[self.i];
            // Anchors.
            if c == '^' && (self.ext || first) {
                self.i += 1;
                items.push(Node::Start);
                continue;
            }
            if c == '$' {
                let at_end = self.i + 1 == self.p.len()
                    || (!self.ext && (self.at("$\\)") || self.at("$\\|")))
                    || (self.ext && matches!(self.p.get(self.i + 1), Some('|') | Some(')')));
                if self.ext || at_end {
                    self.i += 1;
                    items.push(Node::End);
                    continue;
                }
            }
            // `*` at the start of a basic expression is literal.
            if c == '*' && !self.ext && (first || matches!(items.last(), Some(Node::Start))) {
                self.i += 1;
                items.push(Node::Char('*'));
                continue;
            }
            let atom = self.atom(depth)?;
            let atom = self.postfix(atom)?;
            items.push(atom);
        }
        Ok(if items.len() == 1 {
            items.pop().unwrap()
        } else {
            Node::Concat(items)
        })
    }
    fn postfix(&mut self, mut atom: Node) -> Result<Node, RegexError> {
        loop {
            if self.i >= self.p.len() {
                return Ok(atom);
            }
            let c = self.p[self.i];
            let (min, max, len) = if c == '*' {
                (0, None, 1)
            } else if self.ext && c == '+' || !self.ext && self.at("\\+") {
                (1, None, if self.ext { 1 } else { 2 })
            } else if self.ext && c == '?' || !self.ext && self.at("\\?") {
                (0, Some(1), if self.ext { 1 } else { 2 })
            } else if self.ext && c == '{' || !self.ext && self.at("\\{") {
                let save = self.i;
                self.i += if self.ext { 1 } else { 2 };
                match self.interval() {
                    Some((a, b)) => {
                        atom = Node::Repeat(Box::new(atom), a, b);
                        continue;
                    }
                    None => {
                        if self.ext {
                            self.i = save;
                            return Ok(atom);
                        }
                        return self.err();
                    }
                }
            } else {
                return Ok(atom);
            };
            if matches!(atom, Node::Start | Node::End) {
                return self.err();
            }
            self.i += len;
            atom = Node::Repeat(Box::new(atom), min, max);
        }
    }
    fn interval(&mut self) -> Option<(u32, Option<u32>)> {
        let mut a = String::new();
        while self.i < self.p.len() && self.p[self.i].is_ascii_digit() {
            a.push(self.p[self.i]);
            self.i += 1;
        }
        let min: u32 = if a.is_empty() { 0 } else { a.parse().ok()? };
        let mut max = Some(min);
        if self.i < self.p.len() && self.p[self.i] == ',' {
            self.i += 1;
            let mut b = String::new();
            while self.i < self.p.len() && self.p[self.i].is_ascii_digit() {
                b.push(self.p[self.i]);
                self.i += 1;
            }
            max = if b.is_empty() {
                None
            } else {
                Some(b.parse().ok()?)
            };
        } else if a.is_empty() {
            return None;
        }
        let close = if self.ext { "}" } else { "\\}" };
        if !self.at(close) {
            return None;
        }
        self.i += close.len();
        if max.is_some_and(|m| m < min) || min > 1000 {
            return None;
        }
        Some((min, max))
    }
    fn atom(&mut self, depth: usize) -> Result<Node, RegexError> {
        let c = self.p[self.i];
        if self.ext && c == '(' || !self.ext && self.at("\\(") {
            self.i += if self.ext { 1 } else { 2 };
            self.groups += 1;
            let idx = self.groups;
            let inner = self.alt(depth + 1)?;
            let close = if self.ext { ")" } else { "\\)" };
            if !self.at(close) {
                return self.err();
            }
            self.i += close.len();
            return Ok(Node::Group(Box::new(inner), idx));
        }
        if self.ext && c == ')' {
            self.i += 1;
            return Ok(Node::Char(')'));
        }
        if c == '.' {
            self.i += 1;
            return Ok(Node::Any);
        }
        if c == '[' {
            return self.bracket();
        }
        if c == '\\' {
            self.i += 1;
            let e = match self.p.get(self.i) {
                Some(e) => *e,
                None => return self.err(),
            };
            self.i += 1;
            return Ok(match e {
                'w' => Node::Class(vec![Item::Named("alnum".into()), Item::Ch('_')], false),
                'W' => Node::Class(vec![Item::Named("alnum".into()), Item::Ch('_')], true),
                's' => Node::Class(vec![Item::Named("space".into())], false),
                'S' => Node::Class(vec![Item::Named("space".into())], true),
                'd' => Node::Class(vec![Item::Named("digit".into())], false),
                'D' => Node::Class(vec![Item::Named("digit".into())], true),
                'b' => Node::WordB(true),
                'B' => Node::WordB(false),
                '<' => Node::WordStart,
                '>' => Node::WordEnd,
                'n' => Node::Char('\n'),
                't' => Node::Char('\t'),
                '1'..='9' => {
                    let n = e.to_digit(10).unwrap() as usize;
                    if n > self.groups {
                        return self.err();
                    }
                    Node::Backref(n)
                }
                other => Node::Char(other),
            });
        }
        if self.ext && matches!(c, '*' | '+' | '?') {
            return self.err();
        }
        self.i += 1;
        Ok(Node::Char(c))
    }
    fn bracket(&mut self) -> Result<Node, RegexError> {
        self.i += 1;
        let mut neg = false;
        if self.i < self.p.len() && self.p[self.i] == '^' {
            neg = true;
            self.i += 1;
        }
        let mut items = Vec::new();
        let mut first = true;
        loop {
            let c = match self.p.get(self.i) {
                Some(c) => *c,
                None => return self.err(),
            };
            if c == ']' && !first {
                self.i += 1;
                break;
            }
            first = false;
            if c == '[' && self.p.get(self.i + 1) == Some(&':') {
                let rest: String = self.p[self.i + 2..].iter().collect();
                if let Some(end) = rest.find(":]") {
                    let name = rest[..end].to_string();
                    self.i += 2 + name.chars().count() + 2;
                    items.push(Item::Named(name));
                    continue;
                }
            }
            let mut lo = c;
            self.i += 1;
            if c == '\\' {
                if let Some(&n) = self.p.get(self.i) {
                    if matches!(n, ']' | '\\' | '-' | '^' | 'n' | 't') {
                        lo = match n {
                            'n' => '\n',
                            't' => '\t',
                            x => x,
                        };
                        self.i += 1;
                    }
                }
            }
            if self.p.get(self.i) == Some(&'-') && self.p.get(self.i + 1).is_some_and(|&n| n != ']')
            {
                let hi = self.p[self.i + 1];
                self.i += 2;
                if hi < lo {
                    return self.err();
                }
                items.push(Item::Range(lo, hi));
            } else {
                items.push(Item::Ch(lo));
            }
        }
        Ok(Node::Class(items, neg))
    }
}

struct St<'t> {
    t: &'t [char],
    caps: Vec<Option<(usize, usize)>>,
    steps: u64,
    over: bool,
    icase: bool,
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn fold(c: char) -> char {
    c.to_lowercase().next().unwrap_or(c)
}

impl Regex {
    pub fn new(pat: &str, extended: bool, icase: bool) -> Result<Regex, RegexError> {
        let chars: Vec<char> = pat.chars().collect();
        let mut p = Parser {
            p: &chars,
            i: 0,
            ext: extended,
            groups: 0,
        };
        let root = p.alt(0)?;
        if p.i != chars.len() {
            return Err(RegexError::Invalid(pat.to_string()));
        }
        let anchored = match &root {
            Node::Start => true,
            Node::Concat(v) => matches!(v.first(), Some(Node::Start)),
            _ => false,
        };
        Ok(Regex {
            root,
            groups: p.groups,
            icase,
            anchored,
        })
    }

    /// A pattern matching `s` literally (for `grep -F`).
    pub fn literal(s: &str, icase: bool) -> Regex {
        Regex {
            root: Node::Concat(s.chars().map(Node::Char).collect()),
            groups: 0,
            icase,
            anchored: false,
        }
    }

    pub fn find_at(&self, t: &[char], from: usize) -> Result<Option<Match>, RegexError> {
        let last = if self.anchored {
            from.min(t.len())
        } else {
            t.len()
        };
        let mut start = from;
        while start <= last {
            if self.anchored && start > 0 {
                break;
            }
            let mut st = St {
                t,
                caps: vec![None; self.groups + 1],
                steps: 0,
                over: false,
                icase: self.icase,
            };
            let mut end = None;
            let ok = self.m(&self.root, start, &mut st, &mut |p, _| {
                end = Some(p);
                true
            });
            if st.over {
                return Err(RegexError::TooComplex);
            }
            if ok {
                let e = end.unwrap_or(start);
                let mut groups = st.caps;
                groups[0] = Some((start, e));
                return Ok(Some(Match {
                    start,
                    end: e,
                    groups,
                }));
            }
            start += 1;
        }
        Ok(None)
    }

    pub fn is_match(&self, s: &str) -> Result<bool, RegexError> {
        let t: Vec<char> = s.chars().collect();
        Ok(self.find_at(&t, 0)?.is_some())
    }

    fn single(&self, n: &Node, c: char, st: &St) -> Option<bool> {
        Some(match n {
            Node::Char(x) => {
                if st.icase {
                    fold(*x) == fold(c)
                } else {
                    *x == c
                }
            }
            Node::Any => c != '\n',
            Node::Class(items, neg) => {
                let hit = |ch: char| {
                    items.iter().any(|it| match it {
                        Item::Ch(x) => *x == ch,
                        Item::Range(a, b) => *a <= ch && ch <= *b,
                        Item::Named(nm) => crate::pattern::class_name(nm, ch),
                    })
                };
                let mut m = hit(c);
                if st.icase && !m {
                    m = c.to_lowercase().any(hit) || c.to_uppercase().any(hit);
                }
                m != *neg
            }
            _ => return None,
        })
    }

    fn m(
        &self,
        n: &Node,
        pos: usize,
        st: &mut St,
        k: &mut dyn FnMut(usize, &mut St) -> bool,
    ) -> bool {
        st.steps += 1;
        if st.steps > STEP_LIMIT {
            st.over = true;
        }
        if st.over {
            return false;
        }
        match n {
            Node::Char(_) | Node::Any | Node::Class(..) => {
                if pos < st.t.len() && self.single(n, st.t[pos], st) == Some(true) {
                    k(pos + 1, st)
                } else {
                    false
                }
            }
            Node::Start => pos == 0 && k(pos, st),
            Node::End => pos == st.t.len() && k(pos, st),
            Node::WordB(want) => {
                let a = pos > 0 && is_word(st.t[pos - 1]);
                let b = pos < st.t.len() && is_word(st.t[pos]);
                ((a != b) == *want) && k(pos, st)
            }
            Node::WordStart => {
                let a = pos > 0 && is_word(st.t[pos - 1]);
                let b = pos < st.t.len() && is_word(st.t[pos]);
                !a && b && k(pos, st)
            }
            Node::WordEnd => {
                let a = pos > 0 && is_word(st.t[pos - 1]);
                let b = pos < st.t.len() && is_word(st.t[pos]);
                a && !b && k(pos, st)
            }
            Node::Group(inner, idx) => {
                let idx = *idx;
                self.m(inner, pos, st, &mut |p, st: &mut St| {
                    let old = st.caps[idx];
                    st.caps[idx] = Some((pos, p));
                    if k(p, st) {
                        true
                    } else {
                        st.caps[idx] = old;
                        false
                    }
                })
            }
            Node::Concat(v) => self.seq(v, 0, pos, st, k),
            Node::Alt(v) => {
                for a in v {
                    if self.m(a, pos, st, k) {
                        return true;
                    }
                    if st.over {
                        return false;
                    }
                }
                false
            }
            Node::Repeat(inner, min, max) => {
                if matches!(**inner, Node::Char(_) | Node::Any | Node::Class(..)) {
                    // Greedy single-character repetition without recursion.
                    let mut n = 0usize;
                    let cap = max.map(|m| m as usize).unwrap_or(usize::MAX);
                    while n < cap
                        && pos + n < st.t.len()
                        && self.single(inner, st.t[pos + n], st) == Some(true)
                    {
                        n += 1;
                    }
                    let min = *min as usize;
                    if n < min {
                        return false;
                    }
                    let mut i = n;
                    loop {
                        st.steps += 1;
                        if st.steps > STEP_LIMIT {
                            st.over = true;
                            return false;
                        }
                        if k(pos + i, st) {
                            return true;
                        }
                        if i == min {
                            return false;
                        }
                        i -= 1;
                    }
                }
                self.rep(inner, *min, *max, 0, pos, st, k)
            }
            Node::Backref(i) => {
                let (a, b) = match st.caps.get(*i).copied().flatten() {
                    Some(r) => r,
                    None => return false,
                };
                let len = b - a;
                if pos + len > st.t.len() {
                    return false;
                }
                for j in 0..len {
                    let (x, y) = (st.t[a + j], st.t[pos + j]);
                    let eq = if st.icase { fold(x) == fold(y) } else { x == y };
                    if !eq {
                        return false;
                    }
                }
                k(pos + len, st)
            }
        }
    }

    fn seq(
        &self,
        v: &[Node],
        i: usize,
        pos: usize,
        st: &mut St,
        k: &mut dyn FnMut(usize, &mut St) -> bool,
    ) -> bool {
        if i == v.len() {
            return k(pos, st);
        }
        self.m(&v[i], pos, st, &mut |p, st: &mut St| {
            self.seq(v, i + 1, p, st, k)
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn rep(
        &self,
        inner: &Node,
        min: u32,
        max: Option<u32>,
        count: u32,
        pos: usize,
        st: &mut St,
        k: &mut dyn FnMut(usize, &mut St) -> bool,
    ) -> bool {
        if max.is_none_or(|m| count < m) {
            let ok = self.m(inner, pos, st, &mut |p, st: &mut St| {
                if p == pos && count >= min {
                    return false; // an empty iteration makes no progress
                }
                self.rep(inner, min, max, count + 1, p, st, k)
            });
            if ok {
                return true;
            }
        }
        count >= min && k(pos, st)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find(p: &str, ext: bool, s: &str) -> Option<(usize, usize)> {
        let r = Regex::new(p, ext, false).unwrap();
        let t: Vec<char> = s.chars().collect();
        r.find_at(&t, 0).unwrap().map(|m| (m.start, m.end))
    }

    #[test]
    fn basics() {
        assert_eq!(find("b+", true, "abbbc"), Some((1, 4)));
        assert_eq!(find("b\\+", false, "abbbc"), Some((1, 4)));
        assert_eq!(find("b+", false, "ab+c"), Some((1, 3)));
        assert_eq!(find("^a.c$", true, "abc"), Some((0, 3)));
        assert_eq!(find("x|bc", true, "abc"), Some((1, 3)));
        assert_eq!(find("\\(a\\)\\1", false, "xaa"), Some((1, 3)));
        assert_eq!(find("[[:digit:]]{2,3}", true, "a12345"), Some((1, 4)));
        assert_eq!(find("[^a-c]", true, "abcd"), Some((3, 4)));
        assert_eq!(find("\\bfoo\\b", true, "a foo b"), Some((2, 5)));
        assert_eq!(find("(ab)*c", true, "ababc"), Some((0, 5)));
        assert_eq!(find("a*", true, "bbb"), Some((0, 0)));
        assert!(Regex::new("(a", true, false).is_err());
        let r = Regex::new("HeLLo", false, true).unwrap();
        assert!(r.is_match("say hello").unwrap());
    }

    #[test]
    fn pathological_pattern_is_bounded() {
        let r = Regex::new("(a*)*b", true, false).unwrap();
        let t: Vec<char> = "a".repeat(40).chars().collect();
        assert_eq!(r.find_at(&t, 0), Err(RegexError::TooComplex));
    }
}
