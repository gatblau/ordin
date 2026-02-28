//! OH-MENU-2 to OH-MENU-4: **Add to memory** from a menu on a document that has not changed since it
//! was last added answers at once, with **Read it again**; a finished read records what it read.
//! OH-AK-1 to OH-AK-5: **Add to knowledge** does the same against the pages citing the document,
//! and always ends in a page or one plain sentence saying why not.

use std::time::Duration;

use ordin_runtime_adapter::RunEndReason;
use ordin_types::time::Timestamp;
use ordin_types::{PlaceId, RunId, WorkspaceId};

use crate::host::{lock, OrdinHost, COMPONENT};
use crate::store::{self, MenuReadRow};

/// OH-MENU-2, OH-AK-6: the `action` values of `ordin_menu_reads`.
const MEMORY: &str = "add_to_memory";
const KNOWLEDGE: &str = "add_to_knowledge";
/// OH-AK-4: how long the end check waits for the Knowledge Service.
const CITING_TIMEOUT: Duration = Duration::from_secs(5);
/// OH-AK-2: the argument that carries the sentence when the task has no free text.
pub(crate) const KNOWLEDGE_PAGE_ARGUMENT: &str = "knowledge_page";

/// OH-MENU-3: the choice that reads the document again.
pub(crate) const READ_AGAIN: &str = "Read it again";
/// OH-MENU-3: the choice that leaves it as it is.
pub(crate) const THATS_FINE: &str = "That's fine";

/// OH-MENU-2: a pending menu read — the document a menu **Add to memory** is about and the hash of
/// what was read for the check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MenuRead {
    pub place_id: PlaceId,
    pub relative_path: String,
    pub content_hash: String,
}

/// OH-MENU-3: what the check found.
pub(crate) enum MenuCheck {
    /// Same content, and the earlier run's facts are still in memory.
    Unchanged(MenuReadRow, MenuRead),
    /// Read before; the content has changed since.
    Changed(MenuReadRow, MenuRead),
    /// Never read from the menu, or the facts it kept have all been forgotten.
    New(MenuRead),
    /// The document or the earlier facts could not be read; the message goes on as if new, with
    /// nothing pending.
    Unknown,
}

/// OH-MENU-3: a date as the person reads it, "11 February 2026".
pub(crate) fn long_date(t: &Timestamp) -> String {
    let local: chrono::DateTime<chrono::Local> = t.0.into();
    local.format("%-d %B %Y").to_string()
}

/// OH-MENU-3: the question for an unchanged document.
pub(crate) fn already_question(file_name: &str, read_at: &Timestamp) -> String {
    format!(
        "“{file_name}” is already in memory from {}. The document has not changed since.",
        long_date(read_at)
    )
}

/// OH-MENU-3: the line before the turn when the document has changed.
pub(crate) fn changed_line(read_at: &Timestamp) -> String {
    format!(
        "Read before on {}; the document has changed since. Keep only facts that are new or changed.",
        long_date(read_at)
    )
}

/// OH-AK-1: a pending knowledge read — the document a menu **Add to knowledge** is about, the hash
/// read for the check, and when the message was accepted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct KnowledgeRead {
    pub place_id: PlaceId,
    pub relative_path: String,
    pub content_hash: String,
    pub since: Timestamp,
}

impl KnowledgeRead {
    /// A page's source for this document: `place:<place id>:<relative path>`.
    pub(crate) fn location(&self) -> String {
        format!("place:{}:{}", self.place_id, self.relative_path)
    }
}

/// OH-AK-5: what the check found.
pub(crate) enum KnowledgeCheck {
    /// Same content, and a page citing it is still there (its title).
    Unchanged(MenuReadRow, String, KnowledgeRead),
    /// Read before; the content has changed since.
    Changed(MenuReadRow, KnowledgeRead),
    /// Never read from the menu, or no page cites it any more.
    New(KnowledgeRead),
    /// The row or the pages could not be read; the message goes on as if new.
    Unknown(Option<KnowledgeRead>),
}

/// OH-AK-2: the sentence that asks the task to write the page.
pub(crate) fn knowledge_sentence(location: &str) -> String {
    format!(
        "Write a knowledge page from this document with knowledge_write_page, citing it as {location} with the version you read. Say what it explains, in your own words; do not copy it whole."
    )
}

/// OH-AK-5: the question for an unchanged document already in knowledge.
pub(crate) fn already_in_knowledge(file_name: &str, title: &str, read_at: &Timestamp) -> String {
    format!(
        "“{file_name}” is already in knowledge, on the page “{title}”, from {}. The document has not changed since.",
        long_date(read_at)
    )
}

/// OH-AK-5: the line before the turn when the document has changed.
pub(crate) fn knowledge_changed_line(read_at: &Timestamp) -> String {
    format!(
        "Read before on {}; the document has changed since. Update the page that cites it rather than writing a second one.",
        long_date(read_at)
    )
}

/// OH-AK-4: how a knowledge read ended with no page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NoPage {
    Stopped,
    Finished,
    Unknown,
}

/// OH-AK-4: the one plain sentence.
pub(crate) fn no_page_text(file_name: &str, why: NoPage) -> String {
    let reason = match why {
        NoPage::Stopped => "The task stopped before it finished.",
        NoPage::Finished => "The reading finished without writing a page. Ask again to try once more.",
        NoPage::Unknown => {
            return format!(
                "No knowledge page was made from “{file_name}”. Whether a page was made cannot be checked at the moment; look under Knowledge."
            )
        }
    };
    format!("No knowledge page was made from “{file_name}”. {reason}")
}

/// The last part of a place-relative path.
pub(crate) fn file_name(relative_path: &str) -> &str {
    relative_path
        .rsplit('/')
        .next()
        .filter(|n| !n.is_empty())
        .unwrap_or(relative_path)
}

impl OrdinHost {
    /// OH-MENU-3: reads the document's hash and the row of its last menu read.
    // spec: ordin-desktop/components/OrdinHost#OH-MENU-3
    pub(crate) async fn menu_check(
        &self,
        workspace_id: WorkspaceId,
        place_id: PlaceId,
        relative_path: &str,
    ) -> MenuCheck {
        let unknown = |code: &str| {
            tracing::warn!(component = COMPONENT, code, "ordin_host.menu_read_unknown");
            MenuCheck::Unknown
        };
        let file = match self.ports.files.read_file(place_id, relative_path).await {
            Ok(f) => f,
            Err(e) => return unknown(e.code.as_str()),
        };
        let read = MenuRead {
            place_id,
            relative_path: relative_path.to_owned(),
            content_hash: file.hash.0.clone(),
        };
        let row = match self.pool.acquire().await {
            Ok(mut c) => {
                store::menu_read(&mut c, MEMORY, workspace_id, place_id, relative_path).await
            }
            Err(e) => Err(e),
        };
        let row = match row {
            Ok(Some(row)) => row,
            Ok(None) => return MenuCheck::New(read),
            Err(_) => return unknown("OH_STORE_FAILED"),
        };
        if row.content_hash != read.content_hash {
            return MenuCheck::Changed(row, read);
        }
        match self.ports.memory.remembered_in_run(row.run_id).await {
            Ok(kept) if !kept.items.is_empty() => MenuCheck::Unchanged(row, read),
            Ok(_) => MenuCheck::New(read),
            Err(e) => unknown(e.code.as_str()),
        }
    }

    /// OH-MENU-2: the conversation holds `read` until the person's next message or the first task
    /// a delegation starts.
    pub(crate) fn hold_menu_read(&self, workspace_id: WorkspaceId, read: Option<MenuRead>) {
        if let Some(conv) = lock(&self.state).convs.get_mut(&workspace_id) {
            conv.pending_menu_read = read;
        }
    }

    /// OH-MENU-2: the first task started while a menu read is held takes it.
    pub(crate) fn take_menu_read(&self, workspace_id: WorkspaceId) -> Option<MenuRead> {
        lock(&self.state)
            .convs
            .get_mut(&workspace_id)
            .and_then(|c| c.pending_menu_read.take())
    }

    /// OH-MENU-2: a task that took a menu read has ended `Completed`; the read is recorded when the
    /// run kept at least one fact.
    // spec: ordin-desktop/components/OrdinHost#OH-MENU-2
    pub(crate) async fn record_menu_read(
        &self,
        workspace_id: WorkspaceId,
        run_id: RunId,
        read: &MenuRead,
    ) {
        match self.ports.memory.remembered_in_run(run_id).await {
            Ok(kept) if kept.items.is_empty() => {}
            Ok(_) => {
                let row = MenuReadRow {
                    content_hash: read.content_hash.clone(),
                    run_id,
                    read_at: Timestamp::now(),
                };
                let put = match self.pool.acquire().await {
                    Ok(mut c) => {
                        store::put_menu_read(
                            &mut c,
                            MEMORY,
                            workspace_id,
                            read.place_id,
                            &read.relative_path,
                            &row,
                        )
                        .await
                    }
                    Err(e) => Err(e),
                };
                if put.is_err() {
                    tracing::warn!(
                        component = COMPONENT,
                        code = "OH_STORE_FAILED",
                        "ordin_host.menu_read_not_recorded"
                    );
                }
            }
            Err(e) => tracing::warn!(
                component = COMPONENT,
                code = e.code.as_str(),
                "ordin_host.menu_read_not_recorded"
            ),
        }
    }

    /// OH-AK-7: the lines that give Ordin the document's text, cut to `KNOWLEDGE_TEXT_MAX_CHARS`;
    /// `None` (logged) when the file cannot be read or is not UTF-8 text.
    // spec: ordin-desktop/components/OrdinHost#OH-AK-7
    pub(crate) async fn knowledge_text(
        &self,
        place_id: PlaceId,
        relative_path: &str,
    ) -> Option<String> {
        let not_added = |code: &str| {
            tracing::info!(
                component = COMPONENT,
                code,
                "ordin_host.knowledge_text_not_added"
            );
            None
        };
        let file = match self.ports.files.read_file(place_id, relative_path).await {
            Ok(f) => f,
            Err(e) => return not_added(e.code.as_str()),
        };
        let Ok(text) = String::from_utf8(file.bytes) else {
            return not_added("OH_NOT_TEXT");
        };
        Some(knowledge_text_lines(&text))
    }

    /// OH-AK-5: reads the document's hash, the row of its last menu read and the pages citing it.
    // spec: ordin-desktop/components/OrdinHost#OH-AK-5
    pub(crate) async fn knowledge_check(
        &self,
        workspace_id: WorkspaceId,
        place_id: PlaceId,
        relative_path: &str,
    ) -> KnowledgeCheck {
        let unknown = |code: &str, read: Option<KnowledgeRead>| {
            tracing::warn!(component = COMPONENT, code, "ordin_host.menu_read_unknown");
            KnowledgeCheck::Unknown(read)
        };
        let file = match self.ports.files.read_file(place_id, relative_path).await {
            Ok(f) => f,
            Err(e) => return unknown(e.code.as_str(), None),
        };
        let read = KnowledgeRead {
            place_id,
            relative_path: relative_path.to_owned(),
            content_hash: file.hash.0.clone(),
            since: Timestamp::now(),
        };
        let row = match self.pool.acquire().await {
            Ok(mut c) => {
                store::menu_read(&mut c, KNOWLEDGE, workspace_id, place_id, relative_path).await
            }
            Err(e) => Err(e),
        };
        let row = match row {
            Ok(Some(row)) => row,
            Ok(None) => return KnowledgeCheck::New(read),
            Err(_) => return unknown("OH_STORE_FAILED", Some(read)),
        };
        if row.content_hash != read.content_hash {
            return KnowledgeCheck::Changed(row, read);
        }
        let pages = self
            .ports
            .knowledge
            .pages_citing(workspace_id, &read.location(), None)
            .await;
        match pages {
            Ok(p) => match p.into_iter().next() {
                Some(newest) => KnowledgeCheck::Unchanged(row, newest.title, read),
                None => KnowledgeCheck::New(read),
            },
            Err(e) => unknown(e.code.as_str(), Some(read)),
        }
    }

    /// OH-AK-1: the conversation holds `read` until the person's next message or the first task a
    /// delegation starts.
    pub(crate) fn hold_knowledge_read(
        &self,
        workspace_id: WorkspaceId,
        read: Option<KnowledgeRead>,
    ) {
        if let Some(conv) = lock(&self.state).convs.get_mut(&workspace_id) {
            conv.pending_knowledge_read = read;
        }
    }

    /// OH-AK-2: the first task started while a knowledge read is held takes it.
    pub(crate) fn take_knowledge_read(&self, workspace_id: WorkspaceId) -> Option<KnowledgeRead> {
        lock(&self.state)
            .convs
            .get_mut(&workspace_id)
            .and_then(|c| c.pending_knowledge_read.take())
    }

    /// OH-AK-3, OH-AK-4: the end of a knowledge read — a task's (`ended` is its reason) or Ordin's
    /// own turn (`None`). A page citing the document records the read; none posts one sentence.
    // spec: ordin-desktop/components/OrdinHost#OH-AK-3
    // spec: ordin-desktop/components/OrdinHost#OH-AK-4
    pub(crate) async fn finish_knowledge_read(
        &self,
        workspace_id: WorkspaceId,
        run_id: RunId,
        read: &KnowledgeRead,
        ended: Option<RunEndReason>,
    ) {
        let name = file_name(&read.relative_path).to_owned();
        let pages = tokio::time::timeout(
            CITING_TIMEOUT,
            self.ports
                .knowledge
                .pages_citing(workspace_id, &read.location(), Some(read.since)),
        )
        .await;
        let why = match pages {
            Ok(Ok(p)) if !p.is_empty() => {
                self.record_knowledge_read(workspace_id, run_id, read).await;
                return;
            }
            Ok(Ok(_)) => match ended {
                Some(r) if r != RunEndReason::Completed => NoPage::Stopped,
                _ => NoPage::Finished,
            },
            Ok(Err(e)) => {
                tracing::warn!(
                    component = COMPONENT,
                    code = e.code.as_str(),
                    "ordin_host.knowledge_end_unknown"
                );
                NoPage::Unknown
            }
            Err(_) => {
                tracing::warn!(
                    component = COMPONENT,
                    code = "timeout",
                    "ordin_host.knowledge_end_unknown"
                );
                NoPage::Unknown
            }
        };
        if let Err(e) = self
            .show_message(workspace_id, &no_page_text(&name, why))
            .await
        {
            tracing::warn!(
                component = COMPONENT,
                code = e.code().as_str(),
                "ordin_host.knowledge_end_not_shown"
            );
        }
    }

    async fn record_knowledge_read(
        &self,
        workspace_id: WorkspaceId,
        run_id: RunId,
        read: &KnowledgeRead,
    ) {
        let row = MenuReadRow {
            content_hash: read.content_hash.clone(),
            run_id,
            read_at: Timestamp::now(),
        };
        let put = match self.pool.acquire().await {
            Ok(mut c) => {
                store::put_menu_read(
                    &mut c,
                    KNOWLEDGE,
                    workspace_id,
                    read.place_id,
                    &read.relative_path,
                    &row,
                )
                .await
            }
            Err(e) => Err(e),
        };
        if put.is_err() {
            tracing::warn!(
                component = COMPONENT,
                code = "OH_STORE_FAILED",
                "ordin_host.menu_read_not_recorded"
            );
        }
    }
}

/// OH-AK-7: at most this many characters of a document's text go into Ordin's turn, so the text and its
/// cut line fit beside the directory prefix (at most 8,000) within the turn's bound of 16,384 (OH-ANS-3).
pub(crate) const KNOWLEDGE_TEXT_MAX_CHARS: usize = 6_000;

/// OH-AK-7: the lines that follow the `Attached:` line of an Add to knowledge message.
// spec: ordin-desktop/components/OrdinHost#OH-AK-7
pub(crate) fn knowledge_text_lines(text: &str) -> String {
    let mut lines =
        String::from("The document's text follows; you may not be able to open it yourself.\n");
    if text.chars().count() > KNOWLEDGE_TEXT_MAX_CHARS {
        lines.push_str(&crate::host::cut_chars(text, KNOWLEDGE_TEXT_MAX_CHARS));
        lines.push_str("\n(cut here; the document goes on)");
    } else {
        lines.push_str(text);
    }
    lines
}
