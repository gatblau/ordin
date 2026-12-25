//! Gherkin: "Knowledge Service — embeds, link targets and the round trip (KS-OB)", the link-target
//! and heading scenarios (KS-OB-5, KS-OB-6; ADR-152).

use std::time::{Duration, Instant};

use crate::model::{HeadingView, LinkTarget};

use super::rig::Rig;

fn titles(rows: &[LinkTarget]) -> Vec<&str> {
    rows.iter().map(|r| r.title.as_str()).collect()
}

#[tokio::test]
async fn happy_path_prefix_matches_come_before_contained_matches() {
    let rig = Rig::desktop().await;
    rig.write("Supplier rates", "Rates.").await;
    let kestrel = rig
        .write_with("Kestrel", "A supplier.", &["Supplier Kestrel"], &[])
        .await;
    rig.write("Old supplier list", "Old.").await;
    rig.write("Unrelated", "Nothing.").await;
    let rows = rig
        .svc
        .link_targets(rig.w, "sup".into(), None)
        .await
        .unwrap();
    // The spec's example: both prefix matches by name key, then the contained match.
    assert_eq!(
        titles(&rows),
        ["Kestrel", "Supplier rates", "Old supplier list"]
    );
    assert_eq!(rows[0].page_id, kestrel);
    assert_eq!(rows[0].shown, "Supplier Kestrel");
    assert_eq!(rows[0].stem, "Kestrel");
    assert_eq!(rows[1].shown, "Supplier rates");
    assert_eq!(rows[1].stem, "Supplier rates");
}

#[tokio::test]
async fn edge_one_row_per_page_at_most_the_limit() {
    let rig = Rig::desktop().await;
    // Title and alias both match in the prefix group: the title is the row.
    rig.write_with("Supply chain", "x", &["Supply lines"], &[])
        .await;
    for i in 0..25 {
        rig.write(&format!("Sup {i:02}"), "x").await;
    }
    let rows = rig
        .svc
        .link_targets(rig.w, "sup".into(), None)
        .await
        .unwrap();
    assert_eq!(rows.len(), 20);
    let mut ids: Vec<_> = rows.iter().map(|r| r.page_id).collect();
    ids.sort_by_key(ToString::to_string);
    ids.dedup();
    assert_eq!(ids.len(), 20, "one row per page");
    let three = rig
        .svc
        .link_targets(rig.w, "supply".into(), Some(3))
        .await
        .unwrap();
    assert_eq!(three.len(), 1);
    assert_eq!(three[0].shown, "Supply chain");
}

#[tokio::test]
async fn edge_removed_pages_are_never_link_targets() {
    let rig = Rig::desktop().await;
    rig.write("Supplier rates", "x").await;
    let archive = rig.write("Supplier archive", "x").await;
    rig.svc.remove_page(archive).await.unwrap();
    let rows = rig
        .svc
        .link_targets(rig.w, "supplier".into(), None)
        .await
        .unwrap();
    assert_eq!(titles(&rows), ["Supplier rates"]);
    let recent = rig.svc.link_targets(rig.w, " ".into(), None).await.unwrap();
    assert!(!titles(&recent).contains(&"Supplier archive"));
}

#[tokio::test]
async fn edge_an_empty_query_returns_recent_pages_by_title() {
    let rig = Rig::desktop().await;
    rig.write("First", "x").await;
    rig.write_with("Second", "x", &["Other name"], &[]).await;
    let rows = rig
        .svc
        .link_targets(rig.w, String::new(), Some(2))
        .await
        .unwrap();
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|r| r.shown == r.title));
}

#[tokio::test]
async fn error_link_targets_for_a_workspace_in_the_bin() {
    let rig = Rig::desktop().await;
    rig.f
        .workspaces
        .set_state(rig.w, ordin_types::domain::places::WorkspaceState::InBin);
    let e = rig
        .svc
        .link_targets(rig.w, "a".into(), None)
        .await
        .unwrap_err();
    assert_eq!(e.code(), "KNOW_WORKSPACE_NOT_FOUND");
}

#[tokio::test]
async fn happy_path_a_pages_headings_in_body_order() {
    let rig = Rig::desktop().await;
    let p = rig
        .write(
            "Rates",
            "# Rates\n\nText.\n\n```\n## Not a heading\n```\n\n##   Review cycle  ##\n\n### Exceptions\n",
        )
        .await;
    let h = rig.svc.page_headings(p).await.unwrap();
    assert_eq!(
        h,
        [
            HeadingView {
                level: 1,
                text: "Rates".into()
            },
            HeadingView {
                level: 2,
                text: "Review cycle".into()
            },
            HeadingView {
                level: 3,
                text: "Exceptions".into()
            },
        ]
    );
}

#[tokio::test]
async fn error_headings_of_a_removed_or_unknown_page() {
    let rig = Rig::desktop().await;
    let p = rig.write("Gone", "# Gone\n").await;
    rig.svc.remove_page(p).await.unwrap();
    let e = rig.svc.page_headings(p).await.unwrap_err();
    assert_eq!(e.code(), "KNOW_PAGE_REMOVED");
    let e = rig
        .svc
        .page_headings(ordin_types::KnowledgePageId::new())
        .await
        .unwrap_err();
    assert_eq!(e.code(), "KNOW_PAGE_NOT_FOUND");
}

// RFC 33 criterion 11: a page in another workspace is never offered and never embedded
// (KS-OB-4, KS-OB-5 item 3).
#[tokio::test]
async fn edge_pages_of_another_workspace_are_never_offered_or_embedded() {
    let rig = Rig::desktop().await;
    let (w2, _) = rig.workspace("W2");
    let mut req = rig.req("Supplier elsewhere", "Not here.", vec![]);
    req.workspace_id = w2;
    rig.svc
        .write_page(ordin_types::domain::places::KnowledgeAuthor::Ordin, req)
        .await
        .unwrap();
    rig.write("Supplier rates", "Rates.").await;
    let rows = rig
        .svc
        .link_targets(rig.w, "supplier".into(), None)
        .await
        .unwrap();
    assert_eq!(titles(&rows), ["Supplier rates"]);
    let recent = rig
        .svc
        .link_targets(rig.w, String::new(), None)
        .await
        .unwrap();
    assert!(!titles(&recent).contains(&"Supplier elsewhere"));
    let page = rig.write("Embedder", "![[Supplier elsewhere]]\n").await;
    let view = rig.svc.get_page(page).await.unwrap();
    assert_eq!(view.embeds.len(), 1);
    assert_eq!(view.embeds[0].state, crate::model::EmbedState::Missing);
    assert!(view.embeds[0].body_markdown.is_none());
}

/// KS-OB-5 item 7: `link_targets` p95 ≤ 50 ms over 500 pages.
#[tokio::test]
async fn performance_link_targets_over_five_hundred_pages() {
    let rig = Rig::desktop().await;
    for i in 0..500 {
        rig.write(&format!("Page {i:03}"), "x").await;
    }
    let mut times: Vec<Duration> = Vec::new();
    for _ in 0..20 {
        let t = Instant::now();
        let rows = rig
            .svc
            .link_targets(rig.w, "page 1".into(), None)
            .await
            .unwrap();
        times.push(t.elapsed());
        assert_eq!(rows.len(), 20);
    }
    times.sort();
    let p95 = times[18];
    assert!(p95 <= Duration::from_millis(50), "p95 {p95:?}");
}
