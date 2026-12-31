//! The plain progress lines (ClaudeLocalAdapter.md *Hook Relay session events → run events*; never
//! a tool identifier, 11:75).

use ordin_types::wire::rules::ToolOrigin;

/// Holding: the line shown while the hook is held (11:246).
pub(crate) const WAITING_FOR_APPROVAL: &str = "Waiting for your approval";
const DID_NOT_WORK: &str = " (it didn't work)";

fn built_in_line(tool: &str) -> Option<&'static str> {
    match tool {
        "Read" | "Glob" | "Grep" => Some("Read files"),
        "Edit" | "Write" => Some("Changed a file"),
        "Bash" => Some("Ran an approved command"),
        "TodoWrite" => None,
        // At Claude Code 2.1.316 the hook names this tool `Agent`, while `--tools` and the init event
        // say `Task`.
        "Task" | "Agent" => Some("Asked a helper"),
        _ => Some("Used a tool"),
    }
}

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

/// CLA-NOW-6: the agent builder's tools, served by Ordin's `authoring` server: a line for the call
/// that starts and one for the finished call, never the tool's name. An `authoring` tool not in
/// this table has the last row's lines.
// spec: ordin-desktop/components/ClaudeLocalAdapter#CLA-NOW-6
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

/// The `authoring` server's tool named by `mcp__authoring__<tool>`.
fn authoring_tool(tool: &str) -> Option<&str> {
    tool.strip_prefix("mcp__authoring__")
}

/// The server of `mcp__<server>__<tool>` when it is one of Ordin's own servers.
fn ordin_server(tool: &str) -> Option<&str> {
    let server = tool.strip_prefix("mcp__")?.split_once("__")?.0;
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
pub(crate) fn plain_line(tool: &str, origin: &ToolOrigin, succeeded: bool) -> Option<String> {
    // spec: ordin-desktop/components/ClaudeLocalAdapter#CLA-NOW-6
    let authoring = authoring_tool(tool).map(|name| authoring_lines(name).1);
    let line = authoring.or_else(|| match origin {
        ToolOrigin::BuiltIn => built_in_line(tool),
        ToolOrigin::OrdinMcpFront { server } => server_line(server),
        // spec: ordin-desktop/components/ClaudeLocalAdapter#CLA-NOW-7
        // Ordin's own servers can reach here labelled as a package's (the hook names every MCP
        // server a package's, HR-ORIG-1), so they are known by name first.
        ToolOrigin::PackageMcpServer { .. } => match ordin_server(tool) {
            Some(server) => server_line(server),
            None => Some("Used one of the agent's own tools"),
        },
    })?;
    Some(if succeeded {
        line.to_owned()
    } else {
        format!("{line}{DID_NOT_WORK}")
    })
}

/// CLA-NOW-2: the longest text line, in characters.
const TEXT_LINE_MAX: usize = 120;

/// The last component of a path, `/` or `\\` separated; `None` when nothing is left.
fn file_name(path: &str) -> Option<&str> {
    path.rsplit(['/', '\\']).find(|part| !part.is_empty())
}

/// CLA-NOW-1: the line for a call that starts; `None` where the table gives no line. Only the
/// file's name is shown, never its folder.
// spec: ordin-desktop/components/ClaudeLocalAdapter#CLA-NOW-1
pub(crate) fn start_line(tool: &str, file_path: Option<&str>) -> Option<String> {
    let named = |verb: &str| {
        file_path
            .and_then(file_name)
            .map(|name| format!("{verb} {name}…"))
    };
    let line = match tool {
        "Write" | "Edit" | "MultiEdit" => named("Writing")?,
        "Read" => named("Reading")?,
        "Glob" | "Grep" => "Searching files…".to_owned(),
        "Bash" => "Running a command…".to_owned(),
        "Task" | "Agent" => "Asking a helper…".to_owned(),
        // CLA-NOW-4: ordin's own servers that do work the person would want to see.
        // spec: ordin-desktop/components/ClaudeLocalAdapter#CLA-NOW-4
        "mcp__documents__read_document" => named("Reading")?,
        t if t.starts_with("mcp__memory__") => "Checking what it remembers…".to_owned(),
        t if t.starts_with("mcp__sandbox__") => "Running code in the sandbox…".to_owned(),
        t if t.starts_with("mcp__code__") => "Looking at the code…".to_owned(),
        // CLA-NOW-5: Ordin's own reading, searching and planning.
        // spec: ordin-desktop/components/ClaudeLocalAdapter#CLA-NOW-5
        "mcp__knowledge__knowledge_read_page" => "Reading a knowledge page…".to_owned(),
        "mcp__knowledge__knowledge_search_pages" => "Searching the knowledge pages…".to_owned(),
        t if t.starts_with("mcp__knowledge__") => "Looking at the knowledge pages…".to_owned(),
        t if t.starts_with("mcp__documents__") => "Looking at the documents…".to_owned(),
        "mcp__work__plan" => "Planning the work…".to_owned(),
        // spec: ordin-desktop/components/ClaudeLocalAdapter#CLA-NOW-6
        t if authoring_tool(t).is_some() => authoring_lines(authoring_tool(t).unwrap_or_default())
            .0
            .to_owned(),
        _ => return None,
    };
    // CLA-NOW-3: within `RunProgress.line`'s 160 characters.
    Some(cut(&line, 160))
}

/// CLA-NOW-2: the first line of the agent's text that is not blank, with its Markdown markers
/// taken off, cut to 120 characters; `None` when nothing is left.
// spec: ordin-desktop/components/ClaudeLocalAdapter#CLA-NOW-2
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
