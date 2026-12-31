//! Gherkin: "Knowledge Service — embeds, link targets and the round trip (KS-OB)", the embed
//! scenarios (KS-OB-1 to KS-OB-4; ADR-152).

use std::time::{Duration, Instant};

use crate::model::{EmbedState, EmbedView, MAX_EMBED_BYTES};

use super::rig::Rig;
use super::vault::Vault;

fn only(embeds: &[EmbedView]) -> &EmbedView {
    assert_eq!(embeds.len(), 1, "{embeds:?}");
    &embeds[0]
}

#[tokio::test]
async fn happy_path_a_section_embed_is_returned_with_its_content() {
    let v = Vault::open().await;
    let cafe = v.page("Café réunions").await;
    let view = v.rig.svc.get_page(cafe).await.unwrap();
    let e = only(&view.embeds);
    assert_eq!(e.state, EmbedState::Shown);
    assert_eq!(e.section.as_deref(), Some("Review cycle"));
    assert_eq!(
        e.body_markdown.as_deref(),
        Some("## Review cycle\n\nRates are reviewed each quarter. ^rates-rule\n\n")
    );
    assert!(!e.truncated);
    // link_index points at the embed's own link, which is marked as an embed.
    let link = &view.links_out[e.link_index as usize];
    assert!(link.embed);
    assert_eq!(link.section.as_deref(), Some("Review cycle"));
    assert_eq!(view.links_out.iter().filter(|l| l.embed).count(), 1);
}

#[tokio::test]
async fn edge_an_image_embed_gets_no_embed_view() {
    let v = Vault::open().await;
    let notes = v.page("Q3 review notes").await;
    let view = v.rig.svc.get_page(notes).await.unwrap();
    // `![[diagram.png]]` is not a page link (KS-OB-3); `![[Supplier rates]]` is the only embed.
    let e = only(&view.embeds);
    assert_eq!(e.state, EmbedState::Shown);
    assert_eq!(e.target.as_ref().unwrap().title, "Supplier rates");
    assert!(e
        .body_markdown
        .as_deref()
        .unwrap()
        .starts_with("# Supplier rates\n"));
    assert!(view.page.body_markdown.contains("![[diagram.png]]"));
}

#[tokio::test]
async fn edge_two_pages_that_embed_each_other() {
    let rig = Rig::desktop().await;
    let a = rig.write("A", "Top.\n\n![[B]]\n").await;
    rig.write("B", "Middle.\n\n![[A]]\n").await;
    let view = rig.svc.get_page(a).await.unwrap();
    let b = only(&view.embeds);
    assert_eq!(b.state, EmbedState::Shown);
    let back = only(&b.embeds);
    assert_eq!(back.state, EmbedState::Repeated);
    assert!(back.body_markdown.is_none());
    assert!(b.links_out[back.link_index as usize].embed);
}

#[tokio::test]
async fn edge_embeds_nested_deeper_than_three_levels() {
    let rig = Rig::desktop().await;
    let p1 = rig.write("P1", "![[P2]]").await;
    rig.write("P2", "![[P3]]").await;
    rig.write("P3", "![[P4]]").await;
    rig.write("P4", "![[P5]]").await;
    rig.write("P5", "The end.").await;
    let view = rig.svc.get_page(p1).await.unwrap();
    let p2 = only(&view.embeds);
    let p3 = only(&p2.embeds);
    let p4 = only(&p3.embeds);
    let p5 = only(&p4.embeds);
    for shown in [p2, p3, p4] {
        assert_eq!(shown.state, EmbedState::Shown);
    }
    assert_eq!(p5.state, EmbedState::TooDeep);
    assert!(p5.body_markdown.is_none());
}

#[tokio::test]
async fn error_an_embed_of_a_page_that_does_not_exist() {
    let rig = Rig::desktop().await;
    let a = rig.write("A", "![[Nowhere#Somewhere]]").await;
    let view = rig.svc.get_page(a).await.unwrap();
    let e = only(&view.embeds);
    assert_eq!(e.state, EmbedState::Missing);
    assert!(e.target.is_none());
    assert_eq!(e.section.as_deref(), Some("Somewhere"));
}

#[tokio::test]
async fn error_a_section_that_is_not_there() {
    let v = Vault::open().await;
    let rig = &v.rig;
    let a = rig.write("A", "![[Supplier rates#Holidays]]").await;
    let view = rig.svc.get_page(a).await.unwrap();
    let e = only(&view.embeds);
    assert_eq!(e.state, EmbedState::SectionMissing);
    assert!(e.body_markdown.is_none());
}

#[tokio::test]
async fn edge_assembling_embeds_only_reads() {
    let v = Vault::open().await;
    let rig = &v.rig;
    let cafe = v.page("Café réunions").await;
    rig.svc.get_page(cafe).await.unwrap();
    let journal = rig.journal().await.len();
    let files: Vec<usize> = rig
        .f
        .files
        .paths(rig.place)
        .iter()
        .map(|p| rig.f.files.write_count(rig.place, p))
        .collect();
    let target = rig.row(v.page("Supplier rates").await).await;
    rig.svc.get_page(cafe).await.unwrap();
    assert_eq!(rig.journal().await.len(), journal);
    let after: Vec<usize> = rig
        .f
        .files
        .paths(rig.place)
        .iter()
        .map(|p| rig.f.files.write_count(rig.place, p))
        .collect();
    assert_eq!(after, files);
    let again = rig.row(target.id).await;
    assert_eq!(again.file_version, target.file_version);
    assert_eq!(again.state, target.state);
}

#[tokio::test]
async fn edge_more_embeds_than_a_view_shows() {
    let rig = Rig::desktop().await;
    let mut hub = String::new();
    for i in 0..52 {
        rig.write(&format!("Part {i}"), "Short.").await;
        hub.push_str(&format!("![[Part {i}]]\n"));
    }
    let h = rig.write("Hub", &hub).await;
    let view = rig.svc.get_page(h).await.unwrap();
    assert_eq!(view.embeds.len(), 52);
    let shown = view
        .embeds
        .iter()
        .filter(|e| e.state == EmbedState::Shown)
        .count();
    assert_eq!(shown, 50);
    assert_eq!(view.embeds[50].state, EmbedState::TooMany);
    assert_eq!(view.embeds[51].state, EmbedState::TooMany);
}

/// KS-OB-5 item 7: `knowledge.get` with 50 embeds of 64 KiB, p95 ≤ 150 ms.
#[tokio::test]
async fn performance_a_view_with_fifty_full_embeds() {
    let rig = Rig::desktop().await;
    let line = format!("{}\n", "r".repeat(99));
    let body = line.repeat(MAX_EMBED_BYTES / line.len());
    let mut hub = String::new();
    for i in 0..50 {
        rig.write(&format!("Big {i}"), &body).await;
        hub.push_str(&format!("![[Big {i}]]\n"));
    }
    let h = rig.write("Hub", &hub).await;
    let mut times: Vec<Duration> = Vec::new();
    for _ in 0..20 {
        let t = Instant::now();
        let view = rig.svc.get_page(h).await.unwrap();
        times.push(t.elapsed());
        assert!(view.embeds.iter().all(|e| e.state == EmbedState::Shown));
    }
    times.sort();
    let p95 = times[18];
    assert!(p95 <= Duration::from_millis(150), "p95 {p95:?}");
}
