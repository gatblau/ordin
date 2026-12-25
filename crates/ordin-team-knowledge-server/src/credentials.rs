//! The server's own sign-ins to its sources (TKN-BD-1). Only the person who runs the server adds or
//! removes one; a token never leaves the server but to the one host its credential is for.

use ordin_types::wire::team_knowledge::SourceSpec;
use sqlx::PgPool;
use zeroize::Zeroizing;

use crate::error::TeamKnowledgeError;

/// Where the tokens are kept: the Identity Service, which the program puts behind this.
#[async_trait::async_trait]
pub trait SourceTokens: Send + Sync {
    /// `Ok(None)` when there is none of the name. The error is the store's own code.
    async fn token(&self, name: &str) -> Result<Option<Zeroizing<String>>, &'static str>;
    async fn put(&self, name: &str, token: Zeroizing<String>) -> Result<(), &'static str>;
    async fn remove(&self, name: &str) -> Result<(), &'static str>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CredentialUse {
    Git,
    Confluence,
}

impl CredentialUse {
    pub fn as_str(self) -> &'static str {
        match self {
            CredentialUse::Git => "git",
            CredentialUse::Confluence => "confluence",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceCredential {
    pub name: String,
    pub kind: CredentialUse,
    pub host: String,
}

/// Lower-case letters, digits and hyphens, 1 to 40.
pub(crate) fn name_is_valid(name: &str) -> bool {
    (1..=40).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

pub(crate) async fn put(pool: &PgPool, new: &SourceCredential) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO team_knowledge.source_credentials (name, kind, host) VALUES ($1, $2, $3) \
         ON CONFLICT (name) DO UPDATE SET kind = EXCLUDED.kind, host = EXCLUDED.host",
    )
    .bind(&new.name)
    .bind(new.kind.as_str())
    .bind(&new.host)
    .execute(pool)
    .await
    .map(|_| ())
}

pub(crate) async fn list(pool: &PgPool) -> Result<Vec<SourceCredential>, sqlx::Error> {
    let rows: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT name, kind, host FROM team_knowledge.source_credentials ORDER BY name",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(name, kind, host)| SourceCredential {
            name,
            kind: if kind == "git" {
                CredentialUse::Git
            } else {
                CredentialUse::Confluence
            },
            host,
        })
        .collect())
}

pub(crate) async fn remove(pool: &PgPool, name: &str) -> Result<bool, sqlx::Error> {
    let gone = sqlx::query("DELETE FROM team_knowledge.source_credentials WHERE name = $1")
        .bind(name)
        .execute(pool)
        .await?;
    Ok(gone.rows_affected() > 0)
}

/// A credential is for one kind of source at one host: an owner who names it on a source of their own
/// elsewhere is refused, or the server would hand them the token.
// spec: ordin-desktop/components/TeamKnowledgeServer#TKN-BD-3
pub(crate) async fn check(
    pool: &PgPool,
    name: &str,
    spec: &SourceSpec,
    host: &str,
) -> Result<(), TeamKnowledgeError> {
    let kind = match spec {
        SourceSpec::Git { .. } => CredentialUse::Git,
        SourceSpec::Confluence { .. } => CredentialUse::Confluence,
        SourceSpec::SharePoint { .. } => {
            return Err(TeamKnowledgeError::Own("TKN_SOURCE_NEEDS_PER_PERSON"))
        }
    };
    list(pool)
        .await?
        .iter()
        .any(|c| c.name == name && c.kind == kind && c.host == host)
        .then_some(())
        .ok_or(TeamKnowledgeError::Own("TKN_SOURCE_INVALID"))
}
