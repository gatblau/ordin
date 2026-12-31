//! `LeanixAddress` (Internal Logic §2): the checked shared regional host and workspace name.

use crate::error::{code, fail, LeanixError};

/// `ADDRESS_BYTES`: 1–2,048 bytes after trimming.
const ADDRESS_BYTES: usize = 2048;

/// A checked LeanIX address.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct LeanixAddress {
    /// matches LEANIX_HOST, lower-case
    pub host: String,
    /// matches WORKSPACE_NAME, case kept
    pub workspace: String,
}

/// What the person's address says: always the host, and the workspace only as a hint. LeanIX's own
/// addresses don't always name the workspace, so its name is taken from the signed-in page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeanixSite {
    /// matches LEANIX_HOST, lower-case
    pub host: String,
    /// The first part of the path when it could be a workspace name; it may be something else.
    pub workspace_hint: Option<String>,
}

impl LeanixSite {
    /// Internal Logic §2. No network call and no window.
    // spec: ordin-desktop/components/LeanixAdapter#SA-LX-1
    // spec: ordin-desktop/components/LeanixAdapter#LXA-WS-1
    pub fn parse(page_address: &str) -> Result<LeanixSite, LeanixError> {
        let trimmed = page_address.trim();
        if trimmed.is_empty() || trimmed.len() > ADDRESS_BYTES {
            return fail(code::ADDRESS_INVALID);
        }
        let url = url::Url::parse(trimmed).or_else(|_| fail(code::ADDRESS_INVALID))?;
        if url.scheme() != "https"
            || !url.username().is_empty()
            || url.password().is_some()
            || url.port().is_some_and(|p| p != 443)
        {
            return fail(code::ADDRESS_INVALID);
        }
        let host = url
            .host_str()
            .map(str::to_ascii_lowercase)
            .filter(|h| host_ok(h))
            .ok_or_else(|| LeanixError::of(code::ADDRESS_INVALID))?;
        let workspace_hint = url
            .path_segments()
            .and_then(|mut segments| segments.find(|s| !s.is_empty()))
            .and_then(percent_decode)
            .filter(|name| workspace_ok(name));
        Ok(LeanixSite {
            host,
            workspace_hint,
        })
    }

    /// The page the sign-in window opens: the hinted workspace's, or LeanIX's own first page.
    pub fn page_url(&self) -> url::Url {
        match &self.workspace_hint {
            Some(name) => at(&self.host, &format!("/{name}/")),
            None => at(&self.host, "/"),
        }
    }
}

impl LeanixAddress {
    /// "https://{host}/{workspace}/": the page the window shows and loads (SA-LX-9).
    // spec: ordin-desktop/components/LeanixAdapter#SA-LX-9
    pub fn page_url(&self) -> url::Url {
        self.at(&format!("/{}/", self.workspace))
    }

    /// "https://{host}/services/pathfinder/v1/": the API base.
    pub fn api_base(&self) -> url::Url {
        self.at("/services/pathfinder/v1/")
    }

    /// "https://{host}/services/mtm/v1/oauth2/token": the renewal request's address (SA-LX-12).
    // spec: ordin-desktop/components/LeanixAdapter#SA-LX-12
    pub fn renewal_url(&self) -> url::Url {
        self.at("/services/mtm/v1/oauth2/token")
    }

    fn at(&self, path: &str) -> url::Url {
        at(&self.host, path)
    }
}

fn at(host: &str, path: &str) -> url::Url {
    // The host and workspace passed their patterns, so the address always parses.
    url::Url::parse(&format!("https://{host}{path}"))
        .unwrap_or_else(|_| unreachable!("a checked LeanIX address is a valid URL"))
}

/// `LEANIX_HOST` = `^[a-z0-9][a-z0-9-]{0,62}\.leanix\.net$`.
pub(crate) fn host_ok(host: &str) -> bool {
    let Some(label) = host.strip_suffix(".leanix.net") else {
        return false;
    };
    let b = label.as_bytes();
    (1..=63).contains(&b.len())
        && (b[0].is_ascii_lowercase() || b[0].is_ascii_digit())
        && b.iter()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'-')
}

/// `WORKSPACE_NAME` = `^[A-Za-z0-9][A-Za-z0-9_-]{0,63}$`.
pub(crate) fn workspace_ok(name: &str) -> bool {
    let b = name.as_bytes();
    (1..=64).contains(&b.len())
        && b[0].is_ascii_alphanumeric()
        && b.iter()
            .all(|c| c.is_ascii_alphanumeric() || *c == b'_' || *c == b'-')
}

fn percent_decode(segment: &str) -> Option<String> {
    let decoded: Vec<u8> =
        url::form_urlencoded::parse(format!("x={}", segment.replace('+', "%2B")).as_bytes())
            .next()
            .map(|(_, v)| v.into_owned().into_bytes())?;
    String::from_utf8(decoded).ok()
}
