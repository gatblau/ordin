//! Approve for this task (RE-TA-1) and read-only commands (RE-RO-1).
//!
//! Both are decided by the words the shell would run, never by a pattern over the text.

use crate::{policy, shell};

/// A task key longer than this is not offered (RulesEngine.md *Data Model additions*).
const TASK_KEY_MAX: usize = 300;

/// Programs that reach another machine: never approved for a task (RE-TA-1).
const REACHES_OUT: &[&str] = &[
    "curl", "wget", "ssh", "scp", "sftp", "ftp", "rsync", "nc", "ncat", "telnet",
];

/// `git` subcommands that reach another machine: never approved for a task (RE-TA-1).
const GIT_REACHES_OUT: &[&str] = &[
    "push",
    "fetch",
    "pull",
    "clone",
    "remote",
    "submodule",
    "send-email",
];

/// Read-only programs that take any words (RE-RO-1).
const READ_ONLY_PROGRAMS: &[&str] = &[
    "ls", "cat", "head", "tail", "wc", "pwd", "stat", "file", "tree", "du", "which", "grep", "rg",
];

/// The `find` words that write, delete or run something (RE-RO-1).
const FIND_ACTIONS: &[&str] = &[
    "-delete", "-exec", "-execdir", "-ok", "-okdir", "-fprint", "-fprint0", "-fprintf", "-fls",
];

/// Read-only `git` subcommands that take further words (RE-RO-1).
const GIT_READ_ONLY: &[&str] = &["status", "log", "diff", "show"];

/// The task key of a shell command (RE-TA-1 item 2): `<tool> <program>`, or `<tool> git <sub>`.
/// None when the command is not one plain command, or it reaches another machine.
// spec: ordin-desktop/components/RulesEngine#RE-TA-1
pub(crate) fn shell_key(tool: &str, command: &str) -> Option<String> {
    if !policy::one_plain_command(tool, command) {
        return None;
    }
    let reading = shell::read(command);
    let words = &reading.segments.first()?.command;
    let program = shell::program_name(words.first()?);
    if REACHES_OUT.contains(&program.as_str()) {
        return None;
    }
    let key = if program == "git" {
        let (verb, _) = policy::verb_of(words)?;
        let sub = verb.strip_prefix("git.")?;
        if GIT_REACHES_OUT.contains(&sub) {
            return None;
        }
        format!("{tool} git {sub}")
    } else {
        format!("{tool} {program}")
    };
    if policy::git_host_kind(command).is_some() {
        return None;
    }
    bounded(key)
}

/// The task key of a tool that is not a shell tool (RE-TA-1 item 1).
// spec: ordin-desktop/components/RulesEngine#RE-TA-1
pub(crate) fn tool_key(tool: &str) -> Option<String> {
    bounded(tool.to_owned())
}

fn bounded(key: String) -> Option<String> {
    (!key.is_empty() && key.chars().count() <= TASK_KEY_MAX).then_some(key)
}

/// Whether a command only reads (RE-RO-1): it reads plainly, its segments are joined by `|` only,
/// and every segment is on the list.
// spec: ordin-desktop/components/RulesEngine#RE-RO-1
pub(crate) fn read_only(tool: &str, command: &str) -> bool {
    if !policy::reads_plainly(tool, command) || joined_otherwise(command) {
        return false;
    }
    let reading = shell::read(command);
    !reading.segments.is_empty()
        && reading
            .segments
            .iter()
            .all(|segment| segment_reads(&segment.command))
}

/// `;`, `&` (so `&&` too), `||` or a new line anywhere, quoted or not. Refusing a quoted one only
/// asks, which is the safe side.
fn joined_otherwise(command: &str) -> bool {
    command.contains([';', '&', '\n', '\r']) || command.contains("||")
}

fn segment_reads(words: &[String]) -> bool {
    let Some(first) = words.first() else {
        return false;
    };
    let program = shell::program_name(first);
    let rest = &words[1..];
    if READ_ONLY_PROGRAMS.contains(&program.as_str()) {
        return true;
    }
    match program.as_str() {
        "find" => !rest.iter().any(|w| FIND_ACTIONS.contains(&w.as_str())),
        // The subcommand must come straight after `git`: a flag before it (`-c`, `-C`,
        // `--exec-path`) could make git run a program.
        "git" => match rest.split_first() {
            Some((sub, more)) if GIT_READ_ONLY.contains(&sub.as_str()) => !more
                .iter()
                .any(|w| w == "--output" || w.starts_with("--output=") || w == "--ext-diff"),
            Some((sub, more)) => sub == "branch" && more.is_empty(),
            None => false,
        },
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_only_table() {
        let cases = [
            ("ls -la docs", true),
            ("grep -rn TODO src | head -20", true),
            ("git log --oneline -5", true),
            ("git branch", true),
            ("find . -name \"*.md\"", true),
            ("/usr/bin/grep x a.md", true),
            ("find . -name \"*.tmp\" -delete", false),
            ("find . -exec rm {} ;", false),
            ("git branch -D old", false),
            ("git diff --output=x.patch", false),
            ("git diff --ext-diff", false),
            ("git -c core.pager=sh log", false),
            ("cat a.md > b.md", false),
            ("ls; rm a.md", false),
            ("ls && rm a.md", false),
            ("ls || rm a.md", false),
            ("grep x $(cat list)", false),
            ("cat a.md | sh", false),
            ("rm a.md", false),
            ("", false),
        ];
        for (command, want) in cases {
            assert_eq!(read_only("Bash", command), want, "{command}");
        }
        assert!(!read_only("powershell", "ls"));
    }

    #[test]
    fn shell_key_table() {
        let cases = [
            ("npm test", Some("Bash npm")),
            ("/usr/local/bin/npm run build", Some("Bash npm")),
            ("git add a.md", Some("Bash git add")),
            ("git commit -m x", Some("Bash git commit")),
            ("git push origin main", None),
            ("git pull", None),
            ("curl https://example.org", None),
            ("npm test && npm run build", None),
            ("npm test | tee out", None),
            ("echo $HOME", None),
        ];
        for (command, want) in cases {
            assert_eq!(shell_key("Bash", command).as_deref(), want, "{command}");
        }
    }

    #[test]
    fn long_keys_are_not_offered() {
        assert!(tool_key(&"x".repeat(301)).is_none());
        assert_eq!(tool_key("Write").as_deref(), Some("Write"));
    }
}
