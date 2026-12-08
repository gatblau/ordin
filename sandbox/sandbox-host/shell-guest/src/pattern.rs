//! Shell pattern matching (`case`, `[[ == ]]`, `${x#p}`, pathname expansion).
//! A pattern is a char slice in which a backslash escapes the next character, so quoted
//! text in the script stays literal.

/// True if `pat` has an unescaped `*`, `?` or `[`.
pub fn has_glob(pat: &str) -> bool {
    let mut esc = false;
    for c in pat.chars() {
        if esc {
            esc = false;
            continue;
        }
        match c {
            '\\' => esc = true,
            '*' | '?' | '[' => return true,
            _ => {}
        }
    }
    false
}

/// Removes the escaping backslashes of a pattern.
pub fn unescape(pat: &str) -> String {
    let mut out = String::new();
    let mut esc = false;
    for c in pat.chars() {
        if esc {
            out.push(c);
            esc = false;
        } else if c == '\\' {
            esc = true;
        } else {
            out.push(c);
        }
    }
    out
}

/// Escapes every pattern character so `s` matches only itself.
pub fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if matches!(c, '\\' | '*' | '?' | '[' | ']') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

pub fn matches(pat: &str, s: &str) -> bool {
    let p: Vec<char> = pat.chars().collect();
    let t: Vec<char> = s.chars().collect();
    m(&p, &t, false)
}

/// As `matches`, but `*` and `?` never match a leading `.` or a `/` (pathname expansion).
pub fn matches_path(pat: &str, s: &str) -> bool {
    let p: Vec<char> = pat.chars().collect();
    let t: Vec<char> = s.chars().collect();
    if t.first() == Some(&'.')
        && p.first() != Some(&'.')
        && !(p.first() == Some(&'\\') && p.get(1) == Some(&'.'))
    {
        return false;
    }
    m(&p, &t, true)
}

pub fn matches_ci(pat: &str, s: &str) -> bool {
    matches(&pat.to_lowercase(), &s.to_lowercase())
}

fn m(p: &[char], t: &[char], path: bool) -> bool {
    // Iterative matcher with single-star backtracking.
    let (mut pi, mut ti) = (0usize, 0usize);
    let mut star: Option<(usize, usize)> = None;
    while ti < t.len() {
        if pi < p.len() {
            match p[pi] {
                '*' => {
                    star = Some((pi, ti));
                    pi += 1;
                    continue;
                }
                '?' if !(path && t[ti] == '/') => {
                    pi += 1;
                    ti += 1;
                    continue;
                }
                '[' => {
                    if let Some((ok, next)) = class(p, pi, t[ti]) {
                        if ok && !(path && t[ti] == '/') {
                            pi = next;
                            ti += 1;
                            continue;
                        }
                    } else if t[ti] == '[' {
                        pi += 1;
                        ti += 1;
                        continue;
                    }
                }
                '\\' if pi + 1 < p.len() => {
                    if p[pi + 1] == t[ti] {
                        pi += 2;
                        ti += 1;
                        continue;
                    }
                }
                c if c != '?' && c == t[ti] => {
                    pi += 1;
                    ti += 1;
                    continue;
                }
                _ => {}
            }
        }
        match star {
            Some((sp, st)) if !(path && t[st] == '/') => {
                star = Some((sp, st + 1));
                pi = sp + 1;
                ti = st + 1;
            }
            _ => return false,
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

/// Matches `c` against the bracket expression starting at `p[i] == '['`. Returns whether it
/// matched and the index after `]`, or `None` if the bracket is not closed.
pub fn class(p: &[char], i: usize, c: char) -> Option<(bool, usize)> {
    let mut j = i + 1;
    let mut neg = false;
    if j < p.len() && (p[j] == '!' || p[j] == '^') {
        neg = true;
        j += 1;
    }
    let mut matched = false;
    let mut first = true;
    while j < p.len() {
        if p[j] == ']' && !first {
            return Some((matched != neg, j + 1));
        }
        first = false;
        if p[j] == '[' && p.get(j + 1) == Some(&':') {
            if let Some(end) =
                (j + 2..p.len().saturating_sub(1)).find(|&k| p[k] == ':' && p[k + 1] == ']')
            {
                let name: String = p[j + 2..end].iter().collect();
                if class_name(&name, c) {
                    matched = true;
                }
                j = end + 2;
                continue;
            }
        }
        let mut lo = p[j];
        if lo == '\\' && j + 1 < p.len() {
            j += 1;
            lo = p[j];
        }
        if j + 2 < p.len() && p[j + 1] == '-' && p[j + 2] != ']' {
            let mut hi = p[j + 2];
            let mut adv = 3;
            if hi == '\\' && j + 3 < p.len() {
                hi = p[j + 3];
                adv = 4;
            }
            if lo <= c && c <= hi {
                matched = true;
            }
            j += adv;
        } else {
            if lo == c {
                matched = true;
            }
            j += 1;
        }
    }
    None
}

pub fn class_name(name: &str, c: char) -> bool {
    match name {
        "alpha" => c.is_alphabetic(),
        "digit" => c.is_ascii_digit(),
        "alnum" => c.is_alphanumeric(),
        "upper" => c.is_uppercase(),
        "lower" => c.is_lowercase(),
        "space" => c.is_whitespace(),
        "blank" => c == ' ' || c == '\t',
        "punct" => c.is_ascii_punctuation(),
        "xdigit" => c.is_ascii_hexdigit(),
        "cntrl" => c.is_control(),
        "print" => !c.is_control(),
        "graph" => !c.is_control() && c != ' ',
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basic_patterns() {
        assert!(matches("*.txt", "a.txt"));
        assert!(!matches("*.txt", "a.csv"));
        assert!(matches("a?c", "abc"));
        assert!(matches("[a-c]x", "bx"));
        assert!(!matches("[!a-c]x", "bx"));
        assert!(matches("\\*", "*"));
        assert!(!matches("\\*", "a"));
        assert!(matches("[[:digit:]]*", "1abc"));
        assert!(matches("*", ""));
        assert!(!matches_path("*", ".hidden"));
        assert!(matches_path(".*", ".hidden"));
    }
}
