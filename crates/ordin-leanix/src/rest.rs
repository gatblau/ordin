//! The data model and bookmarks through REST (Internal Logic §7).

use serde_json::{Map, Value};

use crate::adapter::LeanixAdapter;
use crate::error::{code, fail, LeanixError, WriteError};
use crate::http::Request;
use crate::types::{uuid_text_ok, BookmarkId, BookmarkSummary, BookmarkType};
use crate::MAX_BOOKMARK_BYTES;

/// §7.3: `data` when it is an object with a string `id`, else the top-level object with one.
fn unwrap_one(json: Value) -> Option<Map<String, Value>> {
    let Value::Object(mut top) = json else {
        return None;
    };
    let has_id = |m: &Map<String, Value>| m.get("id").is_some_and(Value::is_string);
    if let Some(Value::Object(data)) = top.get("data") {
        if has_id(data) {
            if let Some(Value::Object(data)) = top.remove("data") {
                return Some(data);
            }
        }
    }
    has_id(&top).then_some(top)
}

impl LeanixAdapter {
    /// §7.1: the parsed data model, as returned.
    pub async fn data_model(&self) -> Result<Value, LeanixError> {
        let body = self
            .read(Request::get("data_model", "models/dataModel"))
            .await?;
        serde_json::from_slice(&body).or_else(|_| fail(code::RESPONSE_INVALID))
    }

    /// §7.2 (SA-LX-5).
    // spec: ordin-desktop/components/LeanixAdapter#SA-LX-5
    pub async fn bookmarks(
        &self,
        kind: Option<BookmarkType>,
    ) -> Result<Vec<BookmarkSummary>, LeanixError> {
        let mut request = Request::get("bookmarks", "bookmarks");
        if let Some(kind) = kind {
            request.query.push(("bookmarkType", kind.wire().to_owned()));
        }
        let body = self.read(request).await?;
        let json: Value =
            serde_json::from_slice(&body).or_else(|_| fail(code::RESPONSE_INVALID))?;
        let items = match &json {
            Value::Object(top) => match top.get("data") {
                Some(Value::Array(items)) => items,
                _ => return fail(code::RESPONSE_INVALID),
            },
            Value::Array(items) => items,
            _ => return fail(code::RESPONSE_INVALID),
        };
        let mut skipped = 0usize;
        let mut out = Vec::new();
        for item in items {
            let field = |k: &str| item.get(k).and_then(Value::as_str);
            match (field("id"), field("name"), field("type")) {
                (Some(id), Some(name), Some(kind)) if uuid_text_ok(id) => {
                    out.push(BookmarkSummary {
                        id: BookmarkId(id.to_owned()),
                        name: name.to_owned(),
                        kind: kind.to_owned(),
                    })
                }
                _ => skipped += 1,
            }
        }
        if skipped > 0 {
            tracing::debug!(target: "ordin_leanix", count = skipped, "leanix.bookmark_skipped");
        }
        Ok(out)
    }

    /// §7.3: one bookmark, every key kept as received.
    pub async fn bookmark(&self, id: &BookmarkId) -> Result<Map<String, Value>, LeanixError> {
        let id = id.checked()?;
        let body = self
            .read(Request::get("bookmark", format!("bookmarks/{id}")))
            .await?;
        let json: Value =
            serde_json::from_slice(&body).or_else(|_| fail(code::RESPONSE_INVALID))?;
        unwrap_one(json).ok_or_else(|| LeanixError::of(code::RESPONSE_INVALID))
    }

    /// §7.4: sends the body as given, once. LeanIX offers no check-only form for a bookmark.
    pub async fn create_bookmark(
        &self,
        body: &Map<String, Value>,
    ) -> Result<Map<String, Value>, WriteError> {
        let refused = || WriteError::Refused(LeanixError::of(code::ARGUMENT_INVALID));
        if body.contains_key("id") {
            return Err(refused());
        }
        let size = serde_json::to_vec(body).map_err(|_| refused())?.len();
        if size > MAX_BOOKMARK_BYTES {
            return Err(refused());
        }
        let reply = self
            .write(Request::post(
                "create_bookmark",
                "bookmarks",
                Value::Object(body.clone()),
            ))
            .await?;
        serde_json::from_slice::<Value>(&reply)
            .ok()
            .and_then(unwrap_one)
            .ok_or(WriteError::UnknownOutcome)
    }
}
