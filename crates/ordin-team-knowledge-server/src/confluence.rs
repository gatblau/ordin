//! A Confluence source through its REST interface, read only (TKN-BD-2, TKN-BD-5).

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use base64::Engine as _;
use chrono::{DateTime, Utc};
use futures::StreamExt as _;
use reqwest::StatusCode;
use serde::Deserialize;
use url::Url;
use zeroize::Zeroizing;

use crate::error::Failure;

const PAGE_SIZE: usize = 100;
/// An answer's page may be this large before its text is taken out of it.
const RESPONSE_BYTES: usize = 16 * 1024 * 1024;
/// TKN-BD-5.
const REMEMBERED: Duration = Duration::from_secs(60);
const RESTRICTIONS: &str =
    "restrictions.read.restrictions.user,restrictions.read.restrictions.group";

/// What was last seen of a page's own restrictions, by its address.
#[derive(Default)]
pub(crate) struct Restrictions(Mutex<HashMap<String, (Instant, bool)>>);

impl Restrictions {
    fn get(&self, page: &str) -> Option<bool> {
        let held = self.0.lock().unwrap_or_else(|e| e.into_inner());
        held.get(page)
            .filter(|(at, _)| at.elapsed() < REMEMBERED)
            .map(|(_, restricted)| *restricted)
    }

    fn put(&self, page: String, restricted: bool) {
        let mut held = self.0.lock().unwrap_or_else(|e| e.into_inner());
        held.retain(|_, (at, _)| at.elapsed() < REMEMBERED);
        held.insert(page, (Instant::now(), restricted));
    }
}

pub(crate) struct Confluence<'a> {
    pub http: &'a reqwest::Client,
    /// The address the REST paths follow.
    pub base: String,
    pub space: &'a str,
    pub token: Option<Zeroizing<String>>,
    pub restrictions: &'a Restrictions,
}

/// A page as the listing names it.
#[derive(Debug, Clone)]
pub(crate) struct Listed {
    pub id: String,
    pub version: String,
    pub changed: DateTime<Utc>,
}

impl Listed {
    /// The source's head when this is its latest page.
    pub fn head(&self) -> String {
        format!("{} {}@{}", self.changed.to_rfc3339(), self.id, self.version)
    }
}

/// The time of a head that [`Listed::head`] wrote.
pub(crate) fn time_of(head: &str) -> Option<DateTime<Utc>> {
    let (time, _) = head.split_once(' ')?;
    Some(DateTime::parse_from_rfc3339(time).ok()?.to_utc())
}

/// The head of a space with no page.
pub(crate) const EMPTY: &str = "empty";

pub(crate) struct Page {
    pub title: String,
    pub version: String,
    /// The page's storage format.
    pub storage: String,
}

#[derive(Deserialize)]
struct Version {
    number: u64,
    when: DateTime<chrono::FixedOffset>,
}

#[derive(Deserialize)]
struct Links {
    next: Option<String>,
}

#[derive(Deserialize)]
struct List {
    results: Vec<Content>,
    #[serde(rename = "_links")]
    links: Option<Links>,
}

#[derive(Deserialize)]
struct Content {
    id: String,
    #[serde(default)]
    title: String,
    version: Option<Version>,
    ancestors: Option<Vec<Ancestor>>,
    body: Option<Body>,
    restrictions: Option<serde_json::Value>,
}

#[derive(Deserialize)]
struct Ancestor {
    id: String,
}

#[derive(Deserialize)]
struct Body {
    storage: Option<Storage>,
}

#[derive(Deserialize)]
struct Storage {
    value: String,
}

/// A page with no restriction says so with two empty lists; anything else counts as restricted.
fn is_restricted(restrictions: Option<&serde_json::Value>) -> bool {
    !["user", "group"].iter().all(|who| {
        restrictions
            .and_then(|r| r.pointer(&format!("/read/restrictions/{who}/results")))
            .and_then(|r| r.as_array())
            .is_some_and(Vec::is_empty)
    })
}

/// A space key: letters, digits and the marks a personal space has, so it is safe inside a query.
pub(crate) fn space_is_valid(space: &str) -> bool {
    (1..=255).contains(&space.len())
        && space
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"~_-.".contains(&b))
}

fn ids(above: Vec<Ancestor>) -> Vec<String> {
    above.into_iter().map(|a| a.id).collect()
}

fn page_id_is_valid(id: &str) -> bool {
    (1..=20).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_digit())
}

impl Confluence<'_> {
    async fn get<T: serde::de::DeserializeOwned>(
        &self,
        path: &str,
        query: &[(&str, &str)],
    ) -> Result<Option<T>, Failure> {
        let mut address =
            Url::parse(&format!("{}{path}", self.base)).map_err(|_| Failure::Refused)?;
        if !query.is_empty() {
            address.query_pairs_mut().extend_pairs(query);
        }
        let mut request = self
            .http
            .get(address)
            .header(reqwest::header::ACCEPT, "application/json");
        if let Some(token) = &self.token {
            // `address:token` for a site in the cloud; a personal access token alone elsewhere.
            request = if token.contains(':') {
                let pair = Zeroizing::new(
                    base64::engine::general_purpose::STANDARD.encode(token.as_bytes()),
                );
                request.header(
                    reqwest::header::AUTHORIZATION,
                    format!("Basic {}", pair.as_str()),
                )
            } else {
                request.bearer_auth(token.as_str())
            };
        }
        let mut answer = request.send().await.map_err(|_| Failure::Unreachable)?;
        match answer.status() {
            StatusCode::OK => {}
            StatusCode::NOT_FOUND | StatusCode::GONE => return Ok(None),
            StatusCode::BAD_REQUEST | StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => {
                return Err(Failure::Refused)
            }
            _ => return Err(Failure::Unreachable),
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = answer.chunk().await.map_err(|_| Failure::Unreachable)? {
            if bytes.len() + chunk.len() > RESPONSE_BYTES {
                return Err(Failure::Unreachable);
            }
            bytes.extend_from_slice(&chunk);
        }
        serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|_| Failure::Unreachable)
    }

    fn cql(&self) -> String {
        format!(
            "space=\"{}\" and type=page order by lastmodified desc",
            self.space
        )
    }

    async fn list(&self, limit: usize, next: Option<&str>) -> Result<List, Failure> {
        let (cql, limit) = (self.cql(), limit.to_string());
        let query = [
            ("cql", cql.as_str()),
            ("expand", "version"),
            ("limit", limit.as_str()),
        ];
        let answer = match next {
            None => self.get("/rest/api/content/search", &query).await?,
            Some(next) => self.get(next, &[]).await?,
        };
        // A site with no such interface, or no such space, is a source that is not there.
        answer.ok_or(Failure::Refused)
    }

    fn listed(list: &List) -> Vec<Listed> {
        list.results
            .iter()
            .filter(|c| page_id_is_valid(&c.id))
            .filter_map(|c| {
                let version = c.version.as_ref()?;
                Some(Listed {
                    id: c.id.clone(),
                    version: version.number.to_string(),
                    changed: version.when.to_utc(),
                })
            })
            .collect()
    }

    pub async fn head(&self) -> Result<String, Failure> {
        let first = Self::listed(&self.list(1, None).await?);
        Ok(first.first().map_or_else(|| EMPTY.to_owned(), Listed::head))
    }

    /// The pages changed at or after `since` (every page without it), latest first, at most `most`; and
    /// how many there were beyond.
    pub async fn pages(
        &self,
        since: Option<DateTime<Utc>>,
        most: usize,
    ) -> Result<(Vec<Listed>, usize), Failure> {
        let (mut out, mut beyond) = (Vec::new(), 0);
        let mut next: Option<String> = None;
        loop {
            let list = self.list(PAGE_SIZE, next.as_deref()).await?;
            for page in Self::listed(&list) {
                if since.is_some_and(|since| page.changed < since) {
                    return Ok((out, beyond));
                }
                if out.len() == most {
                    beyond += 1;
                } else {
                    out.push(page);
                }
            }
            next = list.links.and_then(|l| l.next).map(|link| {
                // Relative to the site, with or without the path the site itself has.
                link.find("/rest/api/")
                    .map_or(link.clone(), |at| link[at..].to_owned())
            });
            match &next {
                Some(link) if link.starts_with("/rest/api/") && !list.results.is_empty() => {}
                _ => return Ok((out, beyond)),
            }
        }
    }

    async fn content(&self, id: &str, expand: &str) -> Result<Option<Content>, Failure> {
        if !page_id_is_valid(id) {
            return Ok(None);
        }
        match self
            .get(&format!("/rest/api/content/{id}"), &[("expand", expand)])
            .await
        {
            // One page the server may not see is not a source that refuses it.
            Err(Failure::Refused) => Ok(None),
            other => other,
        }
    }

    fn address(&self, id: &str) -> String {
        format!("{} {id}", self.base)
    }

    /// Whether a page above this one is restricted; a page it cannot see counts.
    async fn restricted_above(&self, above: Vec<String>) -> Result<bool, Failure> {
        let mut looks = futures::stream::iter(above.into_iter().map(|id| async move {
            let address = self.address(&id);
            if let Some(known) = self.restrictions.get(&address) {
                return Ok(known);
            }
            let seen = self.content(&id, RESTRICTIONS).await?;
            let restricted = seen.is_none_or(|c| is_restricted(c.restrictions.as_ref()));
            self.restrictions.put(address, restricted);
            Ok(restricted)
        }))
        .buffer_unordered(4);
        while let Some(restricted) = looks.next().await {
            if restricted? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// The page, or `None` when it is gone or restricted, itself or from above.
    // spec: ordin-desktop/components/TeamKnowledgeServer#TKN_SOURCE_NEEDS_PER_PERSON
    pub async fn page(&self, id: &str) -> Result<Option<Page>, Failure> {
        let expand = format!("version,body.storage,ancestors,{RESTRICTIONS}");
        let Some(content) = self.content(id, &expand).await? else {
            return Ok(None);
        };
        let restricted = is_restricted(content.restrictions.as_ref())
            || match content.ancestors {
                Some(above) => self.restricted_above(ids(above)).await?,
                None => true,
            };
        self.restrictions
            .put(format!("{} whole", self.address(id)), restricted);
        let storage = content.body.and_then(|b| b.storage).map(|s| s.value);
        Ok(match (restricted, content.version, storage) {
            (false, Some(version), Some(storage)) => Some(Page {
                title: content.title,
                version: version.number.to_string(),
                storage,
            }),
            _ => None,
        })
    }

    /// Whether every member may still read the page.
    // spec: ordin-desktop/components/TeamKnowledgeServer#TKN-BD-5
    pub async fn still_open(&self, id: &str) -> Result<bool, Failure> {
        let address = format!("{} whole", self.address(id));
        if let Some(restricted) = self.restrictions.get(&address) {
            return Ok(!restricted);
        }
        let seen = self
            .content(id, &format!("ancestors,{RESTRICTIONS}"))
            .await?;
        let restricted = match seen {
            None => true,
            Some(c) if is_restricted(c.restrictions.as_ref()) => true,
            Some(c) => match c.ancestors {
                Some(above) => self.restricted_above(ids(above)).await?,
                None => true,
            },
        };
        self.restrictions.put(address, restricted);
        Ok(!restricted)
    }
}
