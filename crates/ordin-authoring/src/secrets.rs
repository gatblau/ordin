//! AB-5: secrets are replaced before anything is stored. The original text is never written or
//! logged.

use std::sync::OnceLock;

use regex::Regex;

pub const SECRET_REMOVED: &str = "[secret removed]";

fn patterns() -> &'static [Regex] {
    static PATTERNS: OnceLock<Vec<Regex>> = OnceLock::new();
    PATTERNS.get_or_init(|| {
        [
            // A private-key block, from its BEGIN line to its END line (or to the end of the text).
            r"(?s)-----BEGIN [A-Z0-9 ]*PRIVATE KEY-----.*?(-----END [A-Z0-9 ]*PRIVATE KEY-----|\z)",
            // Tokens with a known prefix followed by 20 or more letters, digits, `_` or `-`.
            r"\b(ghp_|gho_|github_pat_|glpat-|xoxb-|xoxp-|sk-)[A-Za-z0-9_\-]{20,}",
            // AWS access key ids.
            r"\bAKIA[A-Z0-9]{16}\b",
        ]
        .iter()
        .map(|p| Regex::new(p).expect("a fixed secret pattern"))
        .collect()
    })
}

fn labelled() -> &'static Regex {
    static LABELLED: OnceLock<Regex> = OnceLock::new();
    LABELLED.get_or_init(|| {
        Regex::new(r"(?i)\b(password|token|secret|api key)(\s*[:=]\s*)(\S+)")
            .expect("a fixed secret pattern")
    })
}

/// `text` with every secret replaced by `[secret removed]`.
// spec: ordin-desktop/components/AuthoringService#AB-5
pub fn remove_secrets(text: &str) -> String {
    let mut out = text.to_owned();
    for pattern in patterns() {
        out = pattern.replace_all(&out, SECRET_REMOVED).into_owned();
    }
    labelled()
        .replace_all(&out, |c: &regex::Captures<'_>| {
            // A value an earlier pattern already replaced is kept as it is.
            if &c[3] == "[secret" {
                c[0].to_owned()
            } else {
                format!("{}{}{}", &c[1], &c[2], SECRET_REMOVED)
            }
        })
        .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_pattern_is_replaced() {
        let cases = [
            (
                "our token: ghp_abcdefghijklmnopqrstuvwxyz0123456789",
                "our token: [secret removed]",
            ),
            (
                "use glpat-abcdefghijklmnopqrstuv now",
                "use [secret removed] now",
            ),
            ("key AKIAABCDEFGHIJKLMNOP here", "key [secret removed] here"),
            ("password = hunter2", "password = [secret removed]"),
            ("API key: abc123", "API key: [secret removed]"),
            (
                "a\n-----BEGIN RSA PRIVATE KEY-----\nMIIE\n-----END RSA PRIVATE KEY-----\nb",
                "a\n[secret removed]\nb",
            ),
            ("short sk-abc stays", "short sk-abc stays"),
            (
                "To the board: short and formal.",
                "To the board: short and formal.",
            ),
        ];
        for (input, expected) in cases {
            assert_eq!(remove_secrets(input), expected, "{input}");
        }
    }
}
