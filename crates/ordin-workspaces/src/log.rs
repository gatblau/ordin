//! The component's log events (WorkspaceService.md *Observability*; Logging.md). Each event is one
//! `tracing` call whose message is the event name. No event carries a workspace name, a folder
//! path, a display name, an email address or domain, an origin location or a file name: logs carry
//! identifiers, kinds, codes and counts.

use ordin_types::{ConfluenceLinkId, PlaceId, SourceLinkId, WorkspaceId};

pub(crate) const COMPONENT: &str = "workspaces";

pub(crate) fn workspace_event(event: &'static str, workspace_id: WorkspaceId) {
    tracing::info!(
        component = COMPONENT,
        workspace_id = workspace_id.to_string().as_str(),
        "{event}"
    );
}

pub(crate) fn source_link_event(event: &'static str, link: SourceLinkId, kind: &'static str) {
    tracing::info!(
        component = COMPONENT,
        source_link_id = link.to_string().as_str(),
        kind,
        "{event}"
    );
}

pub(crate) fn source_link_read(link: SourceLinkId, read: u64, not_read: u64, elapsed_ms: u64) {
    tracing::info!(
        component = COMPONENT,
        source_link_id = link.to_string().as_str(),
        read,
        not_read,
        elapsed_ms,
        "source_link_read"
    );
}

pub(crate) fn link_item_read_failed(link: SourceLinkId, code: &'static str) {
    tracing::warn!(
        component = COMPONENT,
        source_link_id = link.to_string().as_str(),
        code,
        "link_item_read_failed"
    );
}

pub(crate) fn origin_check_done(workspace_id: WorkspaceId, changes: u32, failed: u32) {
    tracing::info!(
        component = COMPONENT,
        workspace_id = workspace_id.to_string().as_str(),
        changes,
        failed,
        "origin_check_done"
    );
}

pub(crate) fn origin_check_failed(link: SourceLinkId, code: &'static str) {
    tracing::warn!(
        component = COMPONENT,
        source_link_id = link.to_string().as_str(),
        code,
        "origin_check_failed"
    );
}

pub(crate) fn grant_set(
    workspace_id: WorkspaceId,
    place_id: PlaceId,
    grantee_kind: &'static str,
    access: &'static str,
) {
    tracing::info!(
        component = COMPONENT,
        workspace_id = workspace_id.to_string().as_str(),
        place_id = place_id.to_string().as_str(),
        grantee_kind,
        access,
        "grant_set"
    );
}

pub(crate) fn grants_publish_failed(workspace_id: WorkspaceId) {
    tracing::warn!(
        component = COMPONENT,
        workspace_id = workspace_id.to_string().as_str(),
        "grants_publish_failed"
    );
}

pub(crate) fn confluence_link_decided(link: ConfluenceLinkId, state: &'static str) {
    tracing::info!(
        component = COMPONENT,
        confluence_link_id = link.to_string().as_str(),
        state,
        "confluence_link_decided"
    );
}

pub(crate) fn workspace_forget_failed(workspace_id: WorkspaceId) {
    tracing::warn!(
        component = COMPONENT,
        workspace_id = workspace_id.to_string().as_str(),
        "workspace_forget_failed"
    );
}

pub(crate) fn approval_event_invalid(seq: u64) {
    tracing::warn!(component = COMPONENT, seq, "approval_event_invalid");
}

pub(crate) fn journal_entry_failed(kind: &str) {
    tracing::warn!(component = COMPONENT, kind, "journal_entry_failed");
}

pub(crate) fn workspace_event_failed(workspace_id: WorkspaceId) {
    tracing::warn!(
        component = COMPONENT,
        workspace_id = workspace_id.to_string().as_str(),
        "workspace_event_failed"
    );
}

pub(crate) fn repository_remote_unknown(link: SourceLinkId) {
    tracing::warn!(
        component = COMPONENT,
        source_link_id = link.to_string().as_str(),
        "repository_remote_unknown"
    );
}

pub(crate) fn working_copy_git_unreadable(link: SourceLinkId) {
    tracing::warn!(
        component = COMPONENT,
        source_link_id = link.to_string().as_str(),
        "working_copy_git_unreadable"
    );
}

pub(crate) fn jira_item_local_change(link: SourceLinkId) {
    tracing::info!(
        component = COMPONENT,
        source_link_id = link.to_string().as_str(),
        "jira_item_local_change"
    );
}

pub(crate) fn jira_item_brought_up_to_date(link: SourceLinkId) {
    tracing::info!(
        component = COMPONENT,
        source_link_id = link.to_string().as_str(),
        "jira_item_brought_up_to_date"
    );
}

/// An undo step after a failure that itself failed; the first failure is still what the caller gets.
pub(crate) fn rollback_failed(step: &'static str, code: &'static str) {
    tracing::warn!(component = COMPONENT, step, code, "rollback_failed");
}

/// A background step that failed and will run again at its next trigger.
pub(crate) fn background_failed(step: &'static str, code: &'static str) {
    tracing::warn!(component = COMPONENT, step, code, "background_failed");
}

/// WS-LF-2: ids only, never the folder.
pub(crate) fn link_filed(workspace_id: WorkspaceId, link: SourceLinkId) {
    tracing::info!(
        component = COMPONENT,
        workspace_id = workspace_id.to_string().as_str(),
        source_link_id = link.to_string().as_str(),
        "link_filed"
    );
}

/// WS-LF-4 to WS-LF-7: the workspace and how many links moved.
pub(crate) fn links_refiled(workspace_id: WorkspaceId, links: u32) {
    tracing::info!(
        component = COMPONENT,
        workspace_id = workspace_id.to_string().as_str(),
        links,
        "links_refiled"
    );
}

/// WS-LF Error Table: a refiling after a folder change could not be written.
pub(crate) fn links_refile_failed(workspace_id: WorkspaceId) {
    tracing::warn!(
        component = COMPONENT,
        workspace_id = workspace_id.to_string().as_str(),
        "links_refile_failed"
    );
}

/// WS-GR-2, WS-GR-6, WS-GR-9: `group_made`, `group_renamed`, `group_folder_removed`; the workspace
/// only, never a group path (WS-GR-13).
// spec: ordin-desktop/components/WorkspaceService#WS-GR-13
pub(crate) fn group_event(event: &'static str, workspace_id: WorkspaceId) {
    workspace_event(event, workspace_id);
}

/// WS-GR-11: the listing for agents could not be written; written again on the next change.
pub(crate) fn group_listing_failed(workspace_id: WorkspaceId) {
    tracing::warn!(
        component = COMPONENT,
        workspace_id = workspace_id.to_string().as_str(),
        "group_listing_failed"
    );
}

/// `workspaces.workflow_commit_set` (WS-CC-6): ids and the new value only.
// spec: ordin-desktop/components/WorkspaceService#WS-CC-6
pub(crate) fn workflow_commit_set(
    workspace_id: WorkspaceId,
    place_id: ordin_types::PlaceId,
    on: bool,
) {
    tracing::info!(
        component = COMPONENT,
        workspace_id = workspace_id.to_string().as_str(),
        place_id = place_id.to_string().as_str(),
        on,
        "workspaces.workflow_commit_set"
    );
}

/// `workspaces.principles_saved` (WS-PR-7): counts only, never the texts.
// spec: ordin-desktop/components/WorkspaceService#WS-PR-7
pub(crate) fn principles_saved(workspace_id: WorkspaceId, principles: usize, boundaries: usize) {
    tracing::info!(
        component = COMPONENT,
        workspace_id = workspace_id.to_string().as_str(),
        principles,
        boundaries,
        "workspaces.principles_saved"
    );
}

/// `workspaces.principles_taken_from_team` (WS-PR-8): counts only.
// spec: ordin-desktop/components/WorkspaceService#WS-PR-8
pub(crate) fn principles_taken_from_team(
    workspace_id: WorkspaceId,
    principles: usize,
    boundaries: usize,
) {
    tracing::info!(
        component = COMPONENT,
        workspace_id = workspace_id.to_string().as_str(),
        principles,
        boundaries,
        "workspaces.principles_taken_from_team"
    );
}

/// `workspaces.autonomy_set` (WS-PR-7).
// spec: ordin-desktop/components/WorkspaceService#WS-PR-7
pub(crate) fn autonomy_set(workspace_id: WorkspaceId, on: bool) {
    tracing::info!(
        component = COMPONENT,
        workspace_id = workspace_id.to_string().as_str(),
        on,
        "workspaces.autonomy_set"
    );
}

/// `workspace.function_set` (WS-FN-2).
// spec: ordin-desktop/components/WorkspaceService#WS-FN-2
pub(crate) fn function_set(workspace_id: WorkspaceId, function: &'static str, on: bool) {
    tracing::info!(
        component = COMPONENT,
        workspace_id = workspace_id.to_string().as_str(),
        function,
        on,
        "workspace.function_set"
    );
}

#[cfg(test)]
mod discard_log_tests {
    use super::*;

    #[derive(Clone, Default)]
    struct Lines(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);
    impl std::io::Write for Lines {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0.lock().expect("lines").extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    /// The text ordin's own log format writes while `f` runs.
    fn logged(f: impl FnOnce()) -> String {
        let lines = Lines::default();
        let writer = lines.clone();
        let subscriber = ordin_types::log::subscriber(move || writer.clone(), tracing::Level::INFO);
        tracing::subscriber::with_default(subscriber, f);
        let text = String::from_utf8(lines.0.lock().expect("lines").clone()).expect("utf-8");
        text
    }

    fn assert_readable(text: &str, event: &str, fields: &[&str]) {
        assert!(text.contains(&format!(r#""event":"{event}""#)), "{text}");
        for field in fields {
            assert!(text.contains(field), "{field} missing: {text}");
        }
        assert!(!text.contains("<debug>"), "{text}");
        assert!(!text.contains("invalid_event_name"), "{text}");
    }

    #[test]
    fn each_failed_rollback_step_is_logged_with_its_step_and_code() {
        for step in [
            "restore_grant",
            "delete_grant",
            "untrack_link",
            "decline_link",
            "publish",
        ] {
            let text = logged(|| rollback_failed(step, "WS_DATASTORE_UNAVAILABLE"));
            assert_readable(
                &text,
                "rollback_failed",
                &[
                    &format!(r#""step":"{step}""#),
                    r#""code":"WS_DATASTORE_UNAVAILABLE""#,
                ],
            );
        }
    }
}
