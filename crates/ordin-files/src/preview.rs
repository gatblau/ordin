//! Previews of the common kinds (FileService.md Internal Logic 4.5).

use std::time::Duration;

use base64::Engine as _;
use ordin_types::PlaceId;

use crate::error::FileError;
use crate::extract::{cut, extract_text};
use crate::paths::{
    self, is_markdown_kind, is_office_kind, is_office_zip_kind, is_text_kind, kind_of, name_of,
    normalise_file,
};
use crate::service::FileService;
use crate::types::Preview;
use crate::versions::blocking;
use crate::{INDEX_MAX_SOURCE_BYTES, PREVIEW_TEXT_BYTES};

const IMAGE_PREVIEW_LIMIT: u64 = 20 * 1024 * 1024;
const PDF_PREVIEW_LIMIT: u64 = 64 * 1024 * 1024;
const THUMBNAIL_LIMIT: Duration = Duration::from_secs(10);

/// FS-TXT-1: bytes read as text when they hold no NUL and are valid UTF-8, allowing one character
/// cut short at the end of the read.
fn reads_as_text(bytes: &[u8]) -> bool {
    if bytes.contains(&0) {
        return false;
    }
    match std::str::from_utf8(bytes) {
        Ok(_) => true,
        Err(e) => e.error_len().is_none() && bytes.len() - e.valid_up_to() < 4,
    }
}

fn b64(bytes: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

impl FileService {
    pub async fn preview(&self, place_id: PlaceId, path: &str) -> Result<Preview, FileError> {
        let path = normalise_file(path)?;
        let place = self.place_row(place_id).await?;
        let abs = paths::confine(&place.root, &path)?;
        let kind = kind_of(name_of(&path));
        let probe = abs.clone();
        let size = blocking(move || {
            std::fs::metadata(&probe)
                .ok()
                .filter(|m| m.is_file())
                .map(|m| m.len())
        })
        .await?
        .ok_or(FileError::NotFound)?;
        // FS-DG-1: a draw.io diagram file is checked before every other branch.
        let holder = crate::diagram::holder_of(name_of(&path));
        if let Some(holder) = holder {
            match self.diagram(&abs, holder, size).await? {
                Ok(preview) => return Ok(preview),
                Err(reason) => tracing::debug!(
                    component = "files",
                    reason = reason.as_str(),
                    "files.diagram_not_read"
                ),
            }
        }
        if matches!(
            kind.as_str(),
            "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg"
        ) {
            if size > IMAGE_PREVIEW_LIMIT {
                return Ok(Preview::None);
            }
            let bytes = self.read_limited(&abs).await?.ok_or(FileError::NotFound)?;
            // An SVG is returned as image bytes; the WebView draws it in an `<img>`, never inline.
            return Ok(Preview::Image {
                media_type: paths::media_type(&kind).to_owned(),
                bytes_b64: b64(&bytes),
            });
        }
        if kind == "pdf" {
            if size > PDF_PREVIEW_LIMIT {
                return Ok(Preview::None);
            }
            let bytes = self.read_limited(&abs).await?.ok_or(FileError::NotFound)?;
            return Ok(Preview::Pdf {
                bytes_b64: b64(&bytes),
            });
        }
        if matches!(kind.as_str(), "html" | "htm" | "xhtml") && size <= PREVIEW_TEXT_BYTES as u64 {
            return page(place.root.clone(), path, abs).await;
        }
        if is_text_kind(&kind) {
            let target = abs.clone();
            let head = blocking(move || -> std::io::Result<Vec<u8>> {
                use std::io::Read;
                let mut buffer = Vec::new();
                std::fs::File::open(&target)?
                    .take(PREVIEW_TEXT_BYTES as u64)
                    .read_to_end(&mut buffer)?;
                Ok(buffer)
            })
            .await?
            .map_err(|_| FileError::NotFound)?;
            return Ok(Preview::Text {
                text: String::from_utf8_lossy(&head).into_owned(),
                markdown: is_markdown_kind(&kind),
                truncated: size > PREVIEW_TEXT_BYTES as u64,
            });
        }
        // FS-DG-5: a `.drawio` that is not a diagram is shown as text when it is valid UTF-8.
        if holder == Some(crate::diagram::Holder::Text) && size <= crate::diagram::DIAGRAM_LIMIT {
            let bytes = self.read_limited(&abs).await?.ok_or(FileError::NotFound)?;
            if let Ok(text) = std::str::from_utf8(&bytes) {
                return Ok(Preview::Text {
                    text: cut(text.to_owned(), PREVIEW_TEXT_BYTES),
                    markdown: false,
                    truncated: size > PREVIEW_TEXT_BYTES as u64,
                });
            }
            return Ok(Preview::None);
        }
        if is_office_kind(&kind) {
            if let Some(png) = thumbnail(&abs).await {
                return Ok(Preview::Thumbnail { png_b64: b64(&png) });
            }
            return office_text(abs, kind, size).await;
        }
        // FS-TXT-1: a file of no known kind (`LICENSE`, `Makefile`, `Dockerfile`, `.env.example`) is shown
        // as text when its start reads as text: no NUL byte and valid UTF-8, a character cut at the end of
        // the read allowed.
        // spec: ordin-desktop/components/FileService#FS-TXT-1
        if holder.is_some() {
            return Ok(Preview::None);
        }
        let target = abs.clone();
        let head = blocking(move || -> std::io::Result<Vec<u8>> {
            use std::io::Read;
            let mut buffer = Vec::new();
            std::fs::File::open(&target)?
                .take(PREVIEW_TEXT_BYTES as u64)
                .read_to_end(&mut buffer)?;
            Ok(buffer)
        })
        .await?
        .map_err(|_| FileError::NotFound)?;
        if reads_as_text(&head) {
            return Ok(Preview::Text {
                text: String::from_utf8_lossy(&head).into_owned(),
                markdown: false,
                truncated: size > PREVIEW_TEXT_BYTES as u64,
            });
        }
        Ok(Preview::None)
    }
}

impl FileService {
    /// FS-DG-3, FS-DG-4: the diagram in a diagram file, or why it was not read (the caller goes on to
    /// the other branches). A file that vanishes is `FILE_NOT_FOUND`, as in every branch.
    // spec: ordin-desktop/components/FileService#FS-DG-3
    // spec: ordin-desktop/components/FileService#FS-DG-4
    // spec: ordin-desktop/components/FileService#FS-DG-5
    async fn diagram(
        &self,
        abs: &std::path::Path,
        holder: crate::diagram::Holder,
        size: u64,
    ) -> Result<Result<Preview, crate::diagram::NotRead>, FileError> {
        if size > crate::diagram::DIAGRAM_LIMIT {
            return Ok(Err(crate::diagram::NotRead::TooLarge));
        }
        let bytes = self.read_limited(abs).await?.ok_or(FileError::NotFound)?;
        let read = blocking(move || crate::diagram::read(holder, &bytes)).await?;
        Ok(read.map(|(xml, pages)| Preview::Diagram { xml, pages }))
    }
}

/// FS-HP-1, FS-HP-5: the file as a cleaned page, or its text when it cannot be cleaned.
// spec: ordin-desktop/components/FileService#FS-HP-1
// spec: ordin-desktop/components/FileService#FS-HP-5
async fn page(
    root: std::path::PathBuf,
    path: String,
    abs: std::path::PathBuf,
) -> Result<Preview, FileError> {
    blocking(move || {
        let bytes = std::fs::read(&abs).map_err(|_| FileError::NotFound)?;
        let source = String::from_utf8_lossy(&bytes).into_owned();
        let cleaned = std::panic::catch_unwind(|| crate::page::clean_page(&root, &path, &source));
        Ok(match cleaned {
            Ok(html) => Preview::Page {
                html,
                source,
                truncated: false,
            },
            Err(_) => Preview::Text {
                text: source,
                markdown: false,
                truncated: false,
            },
        })
    })
    .await?
}

/// With no thumbnail, a `docx`, `xlsx` or `pptx` file's text as the index reads it, one paragraph a
/// line; any other office kind, or a file whose text cannot be read, has no preview (Internal Logic 4.5).
// spec: ordin-desktop/components/FileService#FS-PV-1
async fn office_text(
    abs: std::path::PathBuf,
    kind: String,
    size: u64,
) -> Result<Preview, FileError> {
    if !is_office_zip_kind(&kind) || size > INDEX_MAX_SOURCE_BYTES {
        return Ok(Preview::None);
    }
    let text = blocking(move || {
        std::fs::read(&abs)
            .ok()
            .and_then(|bytes| extract_text(&kind, &bytes).ok().flatten())
    })
    .await?;
    Ok(match text {
        Some(text) if !text.trim().is_empty() => {
            let truncated = text.len() > PREVIEW_TEXT_BYTES;
            Preview::Text {
                text: cut(text.trim_end().to_owned(), PREVIEW_TEXT_BYTES),
                markdown: false,
                truncated,
            }
        }
        _ => Preview::None,
    })
}

/// macOS Quick Look through `/usr/bin/qlmanage`, with a 10 s limit. Other systems, and any failure,
/// give no thumbnail (the screens show the kind's icon).
async fn thumbnail(file: &std::path::Path) -> Option<Vec<u8>> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    let out = std::env::temp_dir().join(format!("ordin-thumb-{}", uuid::Uuid::now_v7()));
    tokio::fs::create_dir_all(&out).await.ok()?;
    let run = tokio::process::Command::new("/usr/bin/qlmanage")
        .arg("-t")
        .arg("-s")
        .arg("1024")
        .arg("-o")
        .arg(&out)
        .arg(file)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true)
        .status();
    let finished = tokio::time::timeout(THUMBNAIL_LIMIT, run).await;
    let png = match finished {
        Ok(Ok(status)) if status.success() => {
            let name = format!("{}.png", file.file_name()?.to_str()?);
            tokio::fs::read(out.join(name)).await.ok()
        }
        _ => None,
    };
    let _ = tokio::fs::remove_dir_all(&out).await;
    png
}
