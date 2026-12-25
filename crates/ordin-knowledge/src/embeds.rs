//! Embeds shown in place (ADR-152; KnowledgeService.md KS-OB-1 to KS-OB-4). Assembling embeds
//! only reads: it writes no file, changes no page and records nothing in the journal (KS-OB-4).
//! Embedded content comes from each target's current body and is never stored.

use std::future::Future;
use std::ops::Range;
use std::pin::Pin;

use ordin_types::KnowledgePageId;

use crate::error::KnowledgeError;
use crate::links::links_out_at;
use crate::markdown::headings;
use crate::model::{
    EmbedState, EmbedView, PageLinkView, MAX_EMBEDS_PER_VIEW, MAX_EMBED_BYTES, MAX_EMBED_DEPTH,
};
use crate::names::name_key;
use crate::store::{self, Conn};

/// KS-OB-1: the embeds of a page's body, in body order.
pub(crate) async fn embeds_of(
    conn: &mut Conn,
    page: KnowledgePageId,
) -> Result<Vec<EmbedView>, KnowledgeError> {
    let links: Vec<PageLinkView> = links_out_at(conn, page)
        .await?
        .into_iter()
        .map(|(l, _)| l)
        .collect();
    let mut path = vec![page];
    let mut shown = 0u32;
    walk(conn, links, 1, &mut path, &mut shown).await
}

type Walk<'a> = Pin<Box<dyn Future<Output = Result<Vec<EmbedView>, KnowledgeError>> + Send + 'a>>;

/// One body's embeds at `depth`; `path` holds the viewed page and every page embedded on the
/// way to this body; `shown` counts embeds shown so far across the view, depth-first.
fn walk<'a>(
    conn: &'a mut Conn,
    links: Vec<PageLinkView>,
    depth: u32,
    path: &'a mut Vec<KnowledgePageId>,
    shown: &'a mut u32,
) -> Walk<'a> {
    Box::pin(async move {
        let mut out = Vec::new();
        for (index, link) in links.into_iter().enumerate() {
            if !link.embed {
                continue;
            }
            let mut view = EmbedView {
                link_index: u32::try_from(index).unwrap_or(u32::MAX),
                state: EmbedState::Missing,
                target: link.target.clone(),
                section: link.section.clone(),
                body_markdown: None,
                links_out: Vec::new(),
                embeds: Vec::new(),
                truncated: false,
            };
            // Items 1 to 4, in order.
            // spec: ordin-desktop/components/KnowledgeService#KS-OB-1
            let Some(target) = link.target else {
                out.push(view);
                continue;
            };
            if path.contains(&target.page_id) {
                view.state = EmbedState::Repeated;
            } else if depth > MAX_EMBED_DEPTH {
                view.state = EmbedState::TooDeep;
            } else if *shown >= MAX_EMBEDS_PER_VIEW {
                view.state = EmbedState::TooMany;
            }
            if view.state != EmbedState::Missing {
                out.push(view);
                continue;
            }
            // Item 5 — a read that fails leaves the embed missing.
            // spec: ordin-desktop/components/KnowledgeService#KS-OB-1
            let Ok(Some(row)) = store::page(conn, target.page_id).await else {
                out.push(view);
                continue;
            };
            // Item 6, KS-OB-2.
            // spec: ordin-desktop/components/KnowledgeService#KS-OB-1
            let range = match &link.section {
                Some(s) => match section_range(&row.body, s) {
                    Some(r) => r,
                    None => {
                        view.state = EmbedState::SectionMissing;
                        out.push(view);
                        continue;
                    }
                },
                None => 0..row.body.len(),
            };
            // Item 7.
            // spec: ordin-desktop/components/KnowledgeService#KS-OB-1
            let (part, truncated) = cut(&row.body[range.clone()]);
            let kept = range.start..range.start + part.len();
            *shown += 1;
            let children: Vec<PageLinkView> = links_out_at(conn, target.page_id)
                .await?
                .into_iter()
                .filter(|(_, at)| kept.contains(at))
                .map(|(l, _)| l)
                .collect();
            path.push(target.page_id);
            let embeds = walk(conn, children.clone(), depth + 1, path, shown).await;
            path.pop();
            view.state = EmbedState::Shown;
            view.body_markdown = Some(part.to_owned());
            view.links_out = children;
            view.embeds = embeds?;
            view.truncated = truncated;
            out.push(view);
        }
        Ok(out)
    })
}

/// KS-OB-2: the byte range of the first heading whose text has the section's name key, up to
/// the next heading of the same or a higher level.
pub(crate) fn section_range(body: &str, section: &str) -> Option<Range<usize>> {
    // spec: ordin-desktop/components/KnowledgeService#KS-OB-2
    if section.starts_with('^') {
        return None;
    }
    let key = name_key(section);
    let all = headings(body);
    let at = all.iter().position(|h| name_key(&h.text) == key)?;
    let level = all[at].level;
    let end = all[at + 1..]
        .iter()
        .find(|h| h.level <= level)
        .map_or(body.len(), |h| h.start);
    Some(all[at].start..end)
}

/// KS-OB-1 item 7: a part over `MAX_EMBED_BYTES` is cut at the last line break at or before the
/// limit, or at the limit on a character boundary when the first line is longer.
fn cut(part: &str) -> (&str, bool) {
    if part.len() <= MAX_EMBED_BYTES {
        return (part, false);
    }
    let end = match part.as_bytes()[..=MAX_EMBED_BYTES]
        .iter()
        .rposition(|b| *b == b'\n')
    {
        Some(nl) if nl > 0 => nl,
        _ => {
            let mut at = MAX_EMBED_BYTES;
            while !part.is_char_boundary(at) {
                at -= 1;
            }
            at
        }
    };
    (&part[..end], true)
}

#[cfg(test)]
mod unit {
    use super::*;

    #[test]
    fn a_section_runs_to_the_next_heading_of_its_level() {
        let body = "# T\n\n## Review cycle\nA\n### Sub\nB\n## Owners\nC\n";
        let r = section_range(body, "review cycle").unwrap();
        assert_eq!(&body[r], "## Review cycle\nA\n### Sub\nB\n");
        assert!(section_range(body, "Holidays").is_none());
        assert!(section_range(body, "^rates-rule").is_none());
    }

    #[test]
    fn a_long_part_is_cut_at_a_line_break() {
        let line = "x".repeat(1000) + "\n";
        let part = line.repeat(70);
        let (kept, truncated) = cut(&part);
        assert!(truncated);
        assert!(kept.len() <= MAX_EMBED_BYTES);
        assert!(kept.ends_with('x'));
        let one = "é".repeat(MAX_EMBED_BYTES);
        let (kept, truncated) = cut(&one);
        assert!(truncated && kept.len() <= MAX_EMBED_BYTES && kept.len() > MAX_EMBED_BYTES - 2);
    }
}
