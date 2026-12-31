//! The plain progress lines (CopilotLocalAdapter.md *Session events → run events*: the Claude Local
//! Adapter's table; never a tool identifier, 11:75).

use ordin_types::wire::rules::ToolOrigin;

/// Holding: the line shown while a tool request waits for a person (11:246).
pub(crate) const WAITING_FOR_APPROVAL: &str = "Waiting for your approval";

/// The Copilot CLI's built-in tools by what they do. The names are the CLI's own; the Copilot
/// compatibility proof (C-02, C-27) confirms them against the pinned CLI.
fn built_in_line(tool: &str) -> &'static str {
    match tool {
        "view" | "read" | "glob" | "grep" => "Read files",
        "edit" | "create" | "write" | "str_replace_editor" => "Changed a file",
        _ => "Used a tool",
    }
}

/// The Claude Local Adapter's server lines: MCP servers by server name.
fn server_line(server: &str) -> Option<&'static str> {
    match server {
        "sandbox" => Some("Ran code in the sandbox"),
        "memory" => Some("Checked what it remembers"),
        "mail" => Some("Worked with email"),
        "work" | "ordin" => None,
        "code" => Some("Looked at the code"),
        "telegram" => Some("Worked with Telegram"),
        "documents" => Some("Looked at the documents"),
        "knowledge" => Some("Looked at the knowledge pages"),
        s if s.starts_with("craft_") => Some("Worked on a file in an ArtCraft app"),
        _ => Some("Used a tool"),
    }
}

/// CPA-NOW-4: the agent builder's tools, served by Ordin's `authoring` server: a line for the call
/// that starts and one for the finished call, never the tool's name. An `authoring` tool not in
/// this table has the last row's lines.
// spec: ordin-desktop/components/CopilotLocalAdapter#CPA-NOW-4
fn authoring_lines(tool: &str) -> (&'static str, &'static str) {
    match tool {
        "interview_start" => ("Starting the interview…", "Started the interview"),
        "interview_state" => ("Reading the interview…", "Read the interview"),
        "interview_record" => ("Noting your answer…", "Noted your answer"),
        "interview_confirm" => ("Confirming a section…", "Confirmed a section"),
        "interview_add_document" => (
            "Adding your document to the interview…",
            "Added your document to the interview",
        ),
        "interview_refused" => (
            "Noting what you'd rather not answer…",
            "Noted what you'd rather not answer",
        ),
        "interview_list" => (
            "Looking at the saved interviews…",
            "Looked at the saved interviews",
        ),
        "description_get" => ("Reading the description…", "Read the description"),
        "cold_review_start" => (
            "Asking for a fresh review of the description…",
            "Asked for a fresh review of the description",
        ),
        "builder_run_start" => ("Starting the build…", "Started the build"),
        "builder_submit_parts" => ("Saving the agent's parts…", "Saved the agent's parts"),
        "builder_run_state" => (
            "Checking how the build is going…",
            "Checked how the build is going",
        ),
        "review_get_drafts" => ("Reading the parts to review…", "Read the parts to review"),
        "review_submit_verdicts" => ("Recording the review…", "Recorded the review"),
        _ => ("Working on the agent…", "Worked on the agent"),
    }
}

/// The server of a tool name in either MCP form when it is one of Ordin's own servers.
fn ordin_server(tool: &str) -> Option<&str> {
    let server = mcp_parts(tool)?.0;
    matches!(
        server,
        "sandbox"
            | "memory"
            | "mail"
            | "work"
            | "ordin"
            | "code"
            | "telegram"
            | "documents"
            | "knowledge"
    )
    .then_some(server)
    .or_else(|| server.starts_with("craft_").then_some(server))
}

/// The line for one finished tool call; `None` where the table gives no line.
pub(crate) fn plain_line(tool: &str, origin: &ToolOrigin) -> Option<String> {
    // spec: ordin-desktop/components/CopilotLocalAdapter#CPA-NOW-4
    if let Some(("authoring", name)) = mcp_parts(tool) {
        return Some(authoring_lines(name).1.to_owned());
    }
    let line = match origin {
        ToolOrigin::BuiltIn => Some(built_in_line(tool)),
        ToolOrigin::OrdinMcpFront { server } => server_line(server),
        // spec: ordin-desktop/components/CopilotLocalAdapter#CPA-NOW-5
        // Ordin's own servers can reach here labelled as a package's (the hook names every MCP
        // server a package's, HR-ORIG-1), so they are known by name first.
        ToolOrigin::PackageMcpServer { .. } => match ordin_server(tool) {
            Some(server) => server_line(server),
            None => Some("Used one of the agent's own tools"),
        },
    }?;
    Some(line.to_owned())
}

/// CPA-NOW-2: the longest text line, in characters.
const TEXT_LINE_MAX: usize = 120;

/// The last component of a path, `/` or `\\` separated; `None` when nothing is left.
fn file_name(path: &str) -> Option<&str> {
    path.rsplit(['/', '\\']).find(|part| !part.is_empty())
}

/// The MCP server and tool of a name in either form the CLI uses: `mcp__<server>__<tool>` or
/// `<server>-<tool>` (as `gate::classify` reads them).
fn mcp_parts(tool: &str) -> Option<(&str, &str)> {
    if let Some(rest) = tool.strip_prefix("mcp__") {
        return rest.split_once("__");
    }
    tool.split_once('-')
}

/// CPA-NOW-1: the line for a call that starts, by the Claude Local Adapter's CLA-NOW-1 and
/// CLA-NOW-4 table in the Copilot CLI's tool names; `None` where the table gives no line. Only the
/// file's name is shown, never its folder.
// spec: ordin-desktop/components/CopilotLocalAdapter#CPA-NOW-1
pub(crate) fn start_line(tool: &str, path: Option<&str>) -> Option<String> {
    let named = |verb: &str| {
        path.and_then(file_name)
            .map(|name| format!("{verb} {name}…"))
    };
    let line = match tool {
        "create" | "edit" | "write" | "str_replace_editor" => named("Writing")?,
        "view" | "read" => named("Reading")?,
        "glob" | "grep" => "Searching files…".to_owned(),
        "bash" => "Running a command…".to_owned(),
        "task" => "Asking a helper…".to_owned(),
        _ => match mcp_parts(tool)? {
            ("documents", "read_document") => named("Reading")?,
            ("memory", _) => "Checking what it remembers…".to_owned(),
            ("sandbox", _) => "Running code in the sandbox…".to_owned(),
            ("code", _) => "Looking at the code…".to_owned(),
            // spec: ordin-desktop/components/CopilotLocalAdapter#CPA-NOW-4
            ("authoring", name) => authoring_lines(name).0.to_owned(),
            _ => return None,
        },
    };
    // CPA-NOW-3: within `RunProgress.line`'s 160 characters.
    Some(cut(&line, 160))
}

/// CPA-NOW-2: the first line of the agent's text that is not blank, with its Markdown markers
/// taken off, cut to 120 characters; `None` when nothing is left.
// spec: ordin-desktop/components/CopilotLocalAdapter#CPA-NOW-2
pub(crate) fn text_line(text: &str) -> Option<String> {
    let first = text.lines().map(str::trim).find(|l| !l.is_empty())?;
    let mut rest = first;
    loop {
        let before = rest;
        rest = rest.trim_start_matches(['#', '>']).trim_start();
        for marker in ["- ", "* ", "+ "] {
            rest = rest.strip_prefix(marker).unwrap_or(rest);
        }
        let digits = rest.chars().take_while(char::is_ascii_digit).count();
        if digits > 0 {
            if let Some(after) = rest[digits..].strip_prefix(". ") {
                rest = after;
            }
        }
        rest = rest.trim_start();
        if rest == before {
            break;
        }
    }
    let words = rest.trim_matches(['*', '_', '`', ' ']).trim();
    (!words.is_empty()).then(|| cut(words, TEXT_LINE_MAX))
}

/// At most `max` characters; a cut line ends in "…" as its last character.
fn cut(line: &str, max: usize) -> String {
    if line.chars().count() <= max {
        return line.to_owned();
    }
    let mut kept: String = line.chars().take(max - 1).collect();
    kept.push('…');
    kept
}

#[cfg(test)]
mod now_tests {
    use super::{plain_line, start_line, text_line};
    use ordin_types::wire::rules::ToolOrigin;

    // CPA-NOW-4: the agent builder's tools each have their own lines, in either name form, whichever
    // origin the call has, and never show the tool's name.
    // spec: ordin-desktop/components/CopilotLocalAdapter#CPA-NOW-4
    #[test]
    fn the_agent_builders_tools_say_what_ordin_is_doing() {
        let package = ToolOrigin::PackageMcpServer {
            server: "authoring".to_owned(),
        };
        for (tool, start, done) in [
            (
                "builder_submit_parts",
                "Saving the agent's parts…",
                "Saved the agent's parts",
            ),
            (
                "review_get_drafts",
                "Reading the parts to review…",
                "Read the parts to review",
            ),
            (
                "something_new",
                "Working on the agent…",
                "Worked on the agent",
            ),
        ] {
            for name in [
                format!("mcp__authoring__{tool}"),
                format!("authoring-{tool}"),
            ] {
                assert_eq!(start_line(&name, None).as_deref(), Some(start), "{name}");
                assert_eq!(plain_line(&name, &package).as_deref(), Some(done), "{name}");
            }
        }
        assert_eq!(
            plain_line("mcp__tools__x", &package).as_deref(),
            Some("Used one of the agent's own tools")
        );
        // CPA-NOW-5: Ordin's own servers labelled as a package's keep their own lines.
        assert_eq!(plain_line("mcp__work__plan", &package), None);
        assert_eq!(plain_line("work-plan", &package), None);
    }

    // spec: ordin-desktop/components/CopilotLocalAdapter#CPA-NOW-1
    #[test]
    fn a_call_that_starts_has_a_line_by_the_table() {
        let cases: &[(&str, Option<&str>, Option<&str>)] = &[
            ("create", Some("/a/b/design.md"), Some("Writing design.md…")),
            ("edit", Some("C:\\w\\x.md"), Some("Writing x.md…")),
            ("edit", None, None),
            ("view", Some("/a/notes.md"), Some("Reading notes.md…")),
            ("view", Some("/"), None),
            ("grep", None, Some("Searching files…")),
            ("glob", None, Some("Searching files…")),
            ("bash", None, Some("Running a command…")),
            ("task", None, Some("Asking a helper…")),
            (
                "mcp__documents__read_document",
                Some("place:01a2:d/deck.pptx"),
                Some("Reading deck.pptx…"),
            ),
            (
                "documents-read_document",
                Some("/w/deck.pptx"),
                Some("Reading deck.pptx…"),
            ),
            (
                "mcp__memory__recall",
                None,
                Some("Checking what it remembers…"),
            ),
            (
                "sandbox-python_sandbox",
                None,
                Some("Running code in the sandbox…"),
            ),
            ("mcp__code__search", None, Some("Looking at the code…")),
            ("mcp__work__plan", None, None),
            ("other", None, None),
        ];
        for (tool, path, want) in cases {
            assert_eq!(start_line(tool, *path).as_deref(), *want, "{tool}");
        }
        let long = format!("/w/{}.md", "n".repeat(300));
        assert_eq!(
            start_line("create", Some(&long)).unwrap().chars().count(),
            160
        );
    }

    // spec: ordin-desktop/components/CopilotLocalAdapter#CPA-NOW-2
    #[test]
    fn the_first_words_of_the_text_are_the_line() {
        assert_eq!(
            text_line("\n\n## 1. **Reading the deck**\nmore").as_deref(),
            Some("Reading the deck")
        );
        assert_eq!(text_line("  \n ``` \n"), None);
        assert_eq!(text_line(&"w".repeat(300)).unwrap().chars().count(), 120);
    }
}
