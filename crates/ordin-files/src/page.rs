//! HTML and XHTML files drawn as cleaned pages (FileService.md FS-HP-1 to FS-HP-5).
//!
//! The file is untrusted. It is cleaned here with `ammonia`; the screens draw the result in a
//! sandboxed frame (ScreensModule.md SM-HP-1). Nothing in the result can fetch, run or navigate.

use std::borrow::Cow;
use std::collections::HashSet;
use std::path::Path;
use std::sync::Mutex;

use base64::Engine as _;

use crate::paths::{self, kind_of};

/// The most images one page inlines, and their total size (FS-HP-3).
const PAGE_IMAGES_MAX: usize = 32;
const PAGE_IMAGE_BYTES_MAX: u64 = 20 * 1024 * 1024;

/// The cleaned page for `source`, the text of the file at `path` (normalised, relative to `root`).
/// A `.confluence.xhtml` file is mapped from Confluence storage format first (FS-HP-4).
// spec: ordin-desktop/components/FileService#FS-HP-2
pub(crate) fn clean_page(root: &Path, path: &str, source: &str) -> String {
    let mapped;
    let html = if path.to_ascii_lowercase().ends_with(".confluence.xhtml") {
        mapped = confluence_to_html(source);
        mapped.as_str()
    } else {
        source
    };
    let folder = paths::parent_of(path).to_owned();
    let root = root.to_path_buf();
    let budget = Mutex::new((0usize, 0u64));
    let mut builder = ammonia::Builder::default();
    builder
        // A link is drawn as its words (FS-HP-2).
        .rm_tags(["a"])
        // No absolute URL survives; a data URL appears only where FS-HP-3 inlines an image.
        .url_schemes(HashSet::new())
        .link_rel(None)
        // Only an image's `src` may name a file; `cite` and the like are dropped.
        .attribute_filter(|element, attribute, value| match attribute {
            "src" if element == "img" => Some(Cow::Borrowed(value)),
            "src" | "cite" | "longdesc" | "href" | "srcset" => None,
            _ => Some(Cow::Borrowed(value)),
        })
        .url_relative(ammonia::UrlRelative::Custom(Box::new(ImageInliner {
            root,
            folder,
            budget,
        })));
    builder.clean(html).to_string()
}

/// Rewrites each relative URL the cleaner keeps (only an `img` `src`) by FS-HP-3.
struct ImageInliner {
    root: std::path::PathBuf,
    folder: String,
    budget: Mutex<(usize, u64)>,
}

impl<'a> ammonia::UrlRelativeEvaluate<'a> for ImageInliner {
    fn evaluate<'url>(&self, url: &'url str) -> Option<Cow<'url, str>> {
        inline_image(&self.root, &self.folder, url, &self.budget).map(Cow::Owned)
    }
}

/// FS-HP-3: a relative image path inside the place, naming an existing raster image within the
/// limits, as a data URL; anything else `None` (the `src` is removed).
// spec: ordin-desktop/components/FileService#FS-HP-3
fn inline_image(
    root: &Path,
    folder: &str,
    url: &str,
    budget: &Mutex<(usize, u64)>,
) -> Option<String> {
    if url.starts_with('/') || url.starts_with('\\') || url.contains(':') {
        return None;
    }
    let mut parts: Vec<&str> = folder.split('/').filter(|p| !p.is_empty()).collect();
    for segment in url.split('/') {
        match segment {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            other => parts.push(other),
        }
    }
    let relative = parts.join("/");
    let kind = kind_of(paths::name_of(&relative));
    if !matches!(kind.as_str(), "png" | "jpg" | "jpeg" | "gif" | "webp") {
        return None;
    }
    let abs = paths::confine(root, &relative).ok()?;
    let size = std::fs::metadata(&abs).ok().filter(|m| m.is_file())?.len();
    if size > PAGE_IMAGE_BYTES_MAX {
        return None;
    }
    {
        let mut used = budget.lock().ok()?;
        if used.0 >= PAGE_IMAGES_MAX || used.1 + size > PAGE_IMAGE_BYTES_MAX {
            return None;
        }
        used.0 += 1;
        used.1 += size;
    }
    let bytes = std::fs::read(&abs).ok()?;
    Some(format!(
        "data:{};base64,{}",
        paths::media_type(&kind),
        base64::engine::general_purpose::STANDARD.encode(bytes)
    ))
}

enum Frame {
    /// `ac:structured-macro`: its name, the `language` parameter, the plain-text body.
    Macro {
        name: String,
        language: String,
        code: String,
    },
    /// `ac:parameter`, captured for the enclosing macro when it names the language.
    Parameter {
        language: bool,
    },
    PlainBody,
    Image {
        file: Option<String>,
    },
    /// `ac:task-list`: a list of its tasks.
    List,
    Task {
        complete: bool,
    },
    TaskStatus,
    /// `ac:task-id`: dropped.
    Dropped,
    /// Any other `ac:` or `ri:` element: its text passes through.
    Transparent,
}

/// Confluence storage format to plain HTML (FS-HP-4); the result is cleaned afterwards.
// spec: ordin-desktop/components/FileService#FS-HP-4
pub(crate) fn confluence_to_html(source: &str) -> String {
    let mut buffers: Vec<String> = vec![String::new()];
    let mut frames: Vec<(String, Frame)> = Vec::new();
    let mut rest = source;
    while let Some(open) = rest.find('<') {
        push_text(&mut buffers, &rest[..open]);
        let tail = &rest[open..];
        if let Some(body) = tail.strip_prefix("<![CDATA[") {
            let end = body.find("]]>").unwrap_or(body.len());
            push_text(&mut buffers, &escape(&body[..end]));
            rest = body.get(end + 3..).unwrap_or("");
            continue;
        }
        if let Some(body) = tail.strip_prefix("<!--") {
            rest = body.find("-->").map(|e| &body[e + 3..]).unwrap_or("");
            continue;
        }
        let Some(close) = tail.find('>') else {
            rest = "";
            break;
        };
        let tag = &tail[1..close];
        rest = &tail[close + 1..];
        let closing = tag.starts_with('/');
        let name: String = tag
            .trim_start_matches('/')
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == ':' || *c == '-')
            .collect::<String>()
            .to_ascii_lowercase();
        if !(name.starts_with("ac:") || name.starts_with("ri:")) {
            // Ordinary HTML is kept as written; the cleaner decides what survives.
            buffers
                .last_mut()
                .expect("root buffer")
                .push_str(&tail[..=close]);
            continue;
        }
        let self_closing = tag.trim_end().ends_with('/');
        if closing {
            if frames.iter().any(|(n, _)| *n == name) {
                while let Some((n, frame)) = frames.pop() {
                    let text = buffers.pop().unwrap_or_default();
                    finish(&mut buffers, &mut frames, frame, text);
                    if n == name {
                        break;
                    }
                }
            }
            continue;
        }
        if name == "ri:attachment" {
            if let Some((_, Frame::Image { file })) = frames.last_mut() {
                *file = attr(tag, "ri:filename");
            }
            continue;
        }
        if name == "ri:url" {
            if let Some((_, Frame::Image { file })) = frames.last_mut() {
                *file = None;
            }
            continue;
        }
        let frame = match name.as_str() {
            "ac:structured-macro" => Frame::Macro {
                name: attr(tag, "ac:name").unwrap_or_default(),
                language: String::new(),
                code: String::new(),
            },
            "ac:parameter" => Frame::Parameter {
                language: attr(tag, "ac:name").as_deref() == Some("language"),
            },
            "ac:plain-text-body" => Frame::PlainBody,
            "ac:image" => Frame::Image { file: None },
            "ac:task-list" => Frame::List,
            "ac:task" => Frame::Task { complete: false },
            "ac:task-status" => Frame::TaskStatus,
            "ac:task-id" => Frame::Dropped,
            _ => Frame::Transparent,
        };
        if self_closing {
            finish(&mut buffers, &mut frames, frame, String::new());
        } else {
            frames.push((name, frame));
            buffers.push(String::new());
        }
    }
    push_text(&mut buffers, rest);
    while let Some((_, frame)) = frames.pop() {
        let text = buffers.pop().unwrap_or_default();
        finish(&mut buffers, &mut frames, frame, text);
    }
    buffers.into_iter().next().unwrap_or_default()
}

fn push_text(buffers: &mut [String], text: &str) {
    if let Some(buffer) = buffers.last_mut() {
        buffer.push_str(text);
    }
}

/// Closes `frame`, whose content is `text`, writing its HTML into the enclosing buffer.
fn finish(buffers: &mut [String], frames: &mut [(String, Frame)], frame: Frame, text: String) {
    let out = match frame {
        Frame::Macro {
            name,
            language,
            code,
        } => match name.as_str() {
            "code" => {
                let mut html = String::new();
                if !language.trim().is_empty() {
                    html.push_str(&format!("<p>{}</p>", language.trim()));
                }
                html.push_str(&format!("<pre><code>{code}</code></pre>"));
                html
            }
            "info" | "note" | "warning" | "tip" => format!("<blockquote>{text}</blockquote>"),
            other => format!("<p>Confluence macro: {}</p>", escape(other)),
        },
        Frame::Parameter { language } => {
            if language {
                if let Some((_, Frame::Macro { language, .. })) = frames.last_mut() {
                    *language = text;
                }
            }
            String::new()
        }
        Frame::PlainBody => {
            if let Some((_, Frame::Macro { code, .. })) = frames.last_mut() {
                code.push_str(&text);
                String::new()
            } else {
                text
            }
        }
        Frame::Image { file } => match file {
            Some(file) => {
                let file = escape(&file);
                format!("<img src=\"{file}\" alt=\"{file}\">")
            }
            None => String::new(),
        },
        Frame::List => format!("<ul>{text}</ul>"),
        Frame::Task { complete } => {
            format!(
                "<li>{}{}</li>",
                if complete { "☑ " } else { "☐ " },
                text.trim()
            )
        }
        Frame::TaskStatus => {
            if text.trim() == "complete" {
                if let Some((_, Frame::Task { complete })) = frames.last_mut() {
                    *complete = true;
                }
            }
            String::new()
        }
        Frame::Dropped => String::new(),
        Frame::Transparent => text,
    };
    if let Some(buffer) = buffers.last_mut() {
        buffer.push_str(&out);
    }
}

fn attr(tag: &str, name: &str) -> Option<String> {
    let at = tag.find(&format!("{name}=\""))? + name.len() + 2;
    let end = tag[at..].find('"')?;
    Some(tag[at..at + end].to_owned())
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
