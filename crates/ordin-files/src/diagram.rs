//! FileService.md FS-DG-1 to FS-DG-5: draw.io diagram files as a diagram preview. The `<mxfile>`
//! document is found in the file (whole text, a PNG's `mxfile` text chunk, or an SVG's `content`
//! attribute) and passed on as saved; compressed pages are left for the viewer to decode.

use std::io::Read as _;

use quick_xml::events::Event;

/// FS-DG-4: a diagram file above this is not read for a diagram (`IMAGE_PREVIEW_LIMIT`, 20 MiB);
/// a compressed PNG chunk is not inflated past it either.
pub(crate) const DIAGRAM_LIMIT: u64 = 20 * 1024 * 1024;

/// FS-DG-4: at most this many page names are listed.
pub(crate) const MAX_PAGES: usize = 100;

/// FS-DG-5: why a diagram file was not read as a diagram (the `reason` of `files.diagram_not_read`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NotRead {
    NoMxfile,
    NotXml,
    NoPages,
    TooLarge,
}

impl NotRead {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            NotRead::NoMxfile => "no_mxfile",
            NotRead::NotXml => "not_xml",
            NotRead::NoPages => "no_pages",
            NotRead::TooLarge => "too_large",
        }
    }
}

/// How the diagram is held in a file of each ending.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Holder {
    /// `.drawio`, `.drawio.xml`: the whole file.
    Text,
    /// `.drawio.png`: the `mxfile` text chunk.
    Png,
    /// `.drawio.svg`: the root element's `content` attribute.
    Svg,
}

/// FS-DG-1: a diagram file by its name, compared without regard to case.
// spec: ordin-desktop/components/FileService#FS-DG-1
pub(crate) fn holder_of(name: &str) -> Option<Holder> {
    let lower = name.to_lowercase();
    if lower.ends_with(".drawio") || lower.ends_with(".drawio.xml") {
        Some(Holder::Text)
    } else if lower.ends_with(".drawio.png") {
        Some(Holder::Png)
    } else if lower.ends_with(".drawio.svg") {
        Some(Holder::Svg)
    } else {
        None
    }
}

/// FS-DG-3: the `<mxfile>` document and its page names, or why there is none.
// spec: ordin-desktop/components/FileService#FS-DG-3
pub(crate) fn read(holder: Holder, bytes: &[u8]) -> Result<(String, Vec<String>), NotRead> {
    let xml = match holder {
        Holder::Text => String::from_utf8(bytes.to_vec()).map_err(|_| NotRead::NotXml)?,
        Holder::Png => png_mxfile(bytes).ok_or(NotRead::NoMxfile)?,
        Holder::Svg => svg_content(bytes)?,
    };
    let pages = pages_of(&xml)?;
    Ok((xml, pages))
}

/// The page names of an `<mxfile>` document: its root must be `mxfile` with one `diagram` child or more.
fn pages_of(xml: &str) -> Result<Vec<String>, NotRead> {
    let mut reader = quick_xml::Reader::from_str(xml);
    let mut depth = 0usize;
    let mut root_seen = false;
    let mut count = 0usize;
    let mut pages = Vec::new();
    loop {
        let event = reader.read_event().map_err(|_| NotRead::NotXml)?;
        let (start, empty) = match &event {
            Event::Start(e) => (Some(e.clone()), false),
            Event::Empty(e) => (Some(e.clone()), true),
            Event::End(_) => {
                depth = depth.saturating_sub(1);
                (None, false)
            }
            Event::Text(t) if depth == 0 && !t.as_ref().trim().is_empty() => {
                return Err(NotRead::NotXml)
            }
            Event::Eof => break,
            _ => (None, false),
        };
        if let Some(e) = start {
            if depth == 0 {
                if root_seen || e.local_name().into_inner() != "mxfile" {
                    return Err(if root_seen {
                        NotRead::NotXml
                    } else {
                        NotRead::NoMxfile
                    });
                }
                root_seen = true;
            } else if depth == 1 && e.local_name().into_inner() == "diagram" {
                count += 1;
                if pages.len() < MAX_PAGES {
                    let name = e
                        .try_get_attribute("name")
                        .ok()
                        .flatten()
                        .and_then(|a| {
                            a.normalized_value(quick_xml::XmlVersion::Implicit1_0)
                                .ok()
                                .map(|v| v.into_owned())
                        })
                        .filter(|n| !n.is_empty())
                        .unwrap_or_else(|| format!("Page-{count}"));
                    pages.push(name);
                }
            }
            if !empty {
                depth += 1;
            }
        }
    }
    if !root_seen {
        return Err(NotRead::NotXml);
    }
    if pages.is_empty() {
        return Err(NotRead::NoPages);
    }
    Ok(pages)
}

/// The text of a PNG's `tEXt` or `zTXt` chunk with the keyword `mxfile`, percent-decoded.
fn png_mxfile(bytes: &[u8]) -> Option<String> {
    const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    if bytes.get(..8)? != SIGNATURE {
        return None;
    }
    let mut at = 8usize;
    while at + 8 <= bytes.len() {
        let len = u32::from_be_bytes(bytes[at..at + 4].try_into().ok()?) as usize;
        let kind = &bytes[at + 4..at + 8];
        let data = bytes.get(at + 8..at.checked_add(8)?.checked_add(len)?)?;
        if kind == b"IEND" {
            return None;
        }
        if kind == b"tEXt" || kind == b"zTXt" {
            let nul = data.iter().position(|b| *b == 0)?;
            if &data[..nul] == b"mxfile" {
                let rest = &data[nul + 1..];
                let raw: Vec<u8> = if kind == b"tEXt" {
                    rest.to_vec()
                } else {
                    // Compression method byte (0 = zlib), then the stream.
                    let (method, stream) = rest.split_first()?;
                    if *method != 0 {
                        return None;
                    }
                    let mut out = Vec::new();
                    flate2::read::ZlibDecoder::new(stream)
                        .take(DIAGRAM_LIMIT)
                        .read_to_end(&mut out)
                        .ok()?;
                    out
                };
                // tEXt is Latin-1; the URI-encoded text is ASCII.
                let text: String = raw.iter().map(|b| char::from(*b)).collect();
                return percent_decode(&text);
            }
        }
        at = at.checked_add(12)?.checked_add(len)?;
    }
    None
}

/// `decodeURIComponent`: `%XX` sequences to bytes, the result read as UTF-8.
fn percent_decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = std::str::from_utf8(bytes.get(i + 1..i + 3)?).ok()?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// The root `<svg>` element's `content` attribute, its character references decoded.
fn svg_content(bytes: &[u8]) -> Result<String, NotRead> {
    let text = std::str::from_utf8(bytes).map_err(|_| NotRead::NotXml)?;
    let mut reader = quick_xml::Reader::from_str(text);
    loop {
        match reader.read_event().map_err(|_| NotRead::NotXml)? {
            Event::Start(e) | Event::Empty(e) => {
                if e.local_name().into_inner() != "svg" {
                    return Err(NotRead::NoMxfile);
                }
                let attr = e
                    .try_get_attribute("content")
                    .map_err(|_| NotRead::NotXml)?
                    .ok_or(NotRead::NoMxfile)?;
                let value = attr
                    .normalized_value(quick_xml::XmlVersion::Implicit1_0)
                    .map_err(|_| NotRead::NotXml)?;
                return Ok(value.into_owned());
            }
            Event::Eof => return Err(NotRead::NoMxfile),
            _ => {}
        }
    }
}
