//! Team Knowledge Server: a team's knowledge sources, read by the ordin server and answered to every
//! member (TeamKnowledgeServer.md; ADR-151). A source is read again only when a question needs it and
//! it has changed; the answer never waits for that.
// spec: ordin-desktop/components/TeamKnowledgeServer#TKN-BD-2

mod address;
mod answer;
mod confluence;
mod credentials;
mod error;
mod git;
mod passages;
mod reading;
mod store;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use chrono::{DateTime, Local, NaiveTime, Utc};
use ordin_journal::ModuleMigrations;
use ordin_service_api::CallOrigin;
use ordin_team_server::{ConflictPolicy, PolicyRefusal, TeamServer};
use ordin_types::domain::register::{TeamChangeSet, TeamFunction, TeamRevision, TeamRole};
use ordin_types::wire::team_knowledge::{KnowledgeSource, SourceSpec};
use ordin_types::{KnowledgeSourceId, TeamId, TeamItemId};
use sqlx::PgPool;
use tokio_util::sync::CancellationToken;
use url::Url;
use zeroize::Zeroizing;

pub use answer::{KnowledgeEvent, NotRefreshed};
pub use credentials::{CredentialUse, SourceCredential, SourceTokens};
pub use error::{TeamKnowledgeError, ALL_CODES};
pub use git::bound_git_waits;

use reading::{Reader, Stage};
use store::Source;

const MODULE: &str = "team_knowledge_server";
/// The nightly check's hour, in the server's own time (Internal Logic 7).
const NIGHTLY_HOUR: u32 = 2;
/// The most sources of one team (TKN-BD-21).
const SOURCES: usize = 50;

/// What a test puts in place of the network: a source's checked `https` address is read at another one.
/// Empty in the program.
#[doc(hidden)]
#[derive(Debug, Clone, Default)]
pub struct TestSeams {
    pub addresses: Vec<(String, String)>,
}

impl TestSeams {
    fn map(&self, address: &str) -> String {
        self.addresses
            .iter()
            .find_map(|(from, to)| {
                address
                    .strip_prefix(from.as_str())
                    .map(|r| format!("{to}{r}"))
            })
            .unwrap_or_else(|| address.to_owned())
    }

    fn is_mapped(&self, spec: &SourceSpec) -> bool {
        address_of(spec).is_some_and(|url| self.map(url.as_str()) != url.as_str())
    }
}

/// The function's policy: sources change through this crate's own commands only, so a change set that
/// claims to be one is refused.
struct NoChangeSets;

#[async_trait::async_trait]
impl ConflictPolicy for NoChangeSets {
    fn function(&self) -> TeamFunction {
        TeamFunction::Knowledge
    }

    async fn apply(
        &self,
        _tx: &mut sqlx::PgConnection,
        _team: TeamId,
        _cs: &TeamChangeSet,
        _revision: TeamRevision,
    ) -> Result<Vec<TeamItemId>, PolicyRefusal> {
        Err(PolicyRefusal::of("SVC_INPUT_INVALID", Vec::new()))
    }
}

/// The checked address of a source.
fn address_of(spec: &SourceSpec) -> Option<Url> {
    match spec {
        SourceSpec::Git { url, .. } => address::parse(url),
        SourceSpec::Confluence { site, .. } => address::parse(site),
        SourceSpec::SharePoint { .. } => None,
    }
}

fn branch_of(spec: &SourceSpec) -> &str {
    match spec {
        SourceSpec::Git { branch, .. } => branch,
        _ => "",
    }
}

/// "<host>/<path>", what an answer names; the host is what a credential is for.
fn key_of(url: &Url, spec: &SourceSpec) -> String {
    let host = url.host_str().unwrap_or_default();
    let path = url.path().trim_matches('/');
    match spec {
        SourceSpec::Confluence { space, .. } => format!("{host}/{space}"),
        _ => format!("{host}/{}", path.strip_suffix(".git").unwrap_or(path)),
    }
}

pub struct TeamKnowledgeServer {
    team: Arc<TeamServer>,
    reader: Arc<Reader>,
}

impl TeamKnowledgeServer {
    /// Module `team_knowledge_server`, PostgreSQL only.
    // spec: ordin-desktop/cross-cutting/DatabaseMigrations#DM-RG-1
    pub fn migrations() -> ModuleMigrations {
        ModuleMigrations {
            module: MODULE,
            sqlite: &[],
            postgres: &[(
                1,
                "team knowledge sources",
                include_str!("sql/postgres_v1.sql"),
            )],
        }
    }

    /// `data_root` is the program's; the clones are kept below `team-knowledge` in it.
    pub fn new(
        pool: PgPool,
        team: Arc<TeamServer>,
        data_root: &std::path::Path,
        tokens: Arc<dyn SourceTokens>,
    ) -> Result<TeamKnowledgeServer, reqwest::Error> {
        Self::with_seams(pool, team, data_root, tokens, TestSeams::default())
    }

    #[doc(hidden)]
    pub fn with_seams(
        pool: PgPool,
        team: Arc<TeamServer>,
        data_root: &std::path::Path,
        tokens: Arc<dyn SourceTokens>,
        seams: TestSeams,
    ) -> Result<TeamKnowledgeServer, reqwest::Error> {
        // A redirect stays on its host and scheme, so a token goes nowhere else (TKN-BD-3).
        let same_host = reqwest::redirect::Policy::custom(|attempt| {
            let stays = attempt.previous().first().is_some_and(|first| {
                first.host_str() == attempt.url().host_str()
                    && first.scheme() == attempt.url().scheme()
                    && first.port_or_known_default() == attempt.url().port_or_known_default()
            });
            if stays && attempt.previous().len() <= 3 {
                attempt.follow()
            } else {
                attempt.stop()
            }
        });
        let http = reqwest::Client::builder()
            .dns_resolver(Arc::new(address::OutsideOnly))
            .redirect(same_host)
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(60))
            .build()?;
        let root: PathBuf = data_root.join("team-knowledge");
        Ok(TeamKnowledgeServer {
            team,
            reader: Arc::new(Reader::new(pool, root, tokens, http, seams)),
        })
    }

    /// What the program registers with the Team Server.
    // spec: ordin-desktop/components/TeamKnowledgeServer#TeamFunction::Knowledge
    pub fn policy(&self) -> Arc<dyn ConflictPolicy> {
        Arc::new(NoChangeSets)
    }

    /// Stops every read in progress.
    pub fn stop(&self) {
        self.reader.stop.cancel();
    }

    #[doc(hidden)]
    pub fn documents_read(&self) -> u64 {
        self.reader
            .documents_read
            .load(std::sync::atomic::Ordering::Relaxed)
    }

    async fn allow(
        &self,
        team: TeamId,
        origin: &CallOrigin,
        lowest: TeamRole,
    ) -> Result<(), TeamKnowledgeError> {
        self.team.authorise(team, origin, lowest).await?;
        self.team.require_function(TeamFunction::Knowledge).await?;
        Ok(())
    }

    /// `team_knowledge.sources`.
    // spec: ordin-desktop/components/TeamKnowledgeServer#team_knowledge.sources
    pub async fn sources(
        &self,
        team: TeamId,
        origin: &CallOrigin,
    ) -> Result<Vec<KnowledgeSource>, TeamKnowledgeError> {
        self.allow(team, origin, TeamRole::Reader).await?;
        let held = store::sources(&self.reader.pool, Some(team)).await?;
        Ok(held.into_iter().map(|s| s.view).collect())
    }

    async fn source(
        &self,
        team: TeamId,
        id: KnowledgeSourceId,
    ) -> Result<Source, TeamKnowledgeError> {
        store::sources(&self.reader.pool, Some(team))
            .await?
            .into_iter()
            .find(|s| s.view.id == id)
            .ok_or(TeamKnowledgeError::Own("TKN_SOURCE_UNKNOWN"))
    }

    /// `team_knowledge.add_source`: answers at once; the first read runs in the background. A source
    /// the team has already takes the new statement and credential.
    // spec: ordin-desktop/components/TeamKnowledgeServer#team_knowledge.add_source
    // spec: ordin-desktop/components/TeamKnowledgeServer#TKN-BD-6
    pub async fn add_source(
        &self,
        team: TeamId,
        origin: &CallOrigin,
        spec: SourceSpec,
        readable_by_every_member: bool,
        credential: Option<String>,
    ) -> Result<KnowledgeSource, TeamKnowledgeError> {
        self.allow(team, origin, TeamRole::Owner).await?;
        if !readable_by_every_member || matches!(spec, SourceSpec::SharePoint { .. }) {
            return Err(TeamKnowledgeError::Own("TKN_SOURCE_NEEDS_PER_PERSON"));
        }
        let invalid = TeamKnowledgeError::Own("TKN_SOURCE_INVALID");
        let url = address_of(&spec).ok_or(invalid.clone())?;
        let (named, branch) = match &spec {
            SourceSpec::Git { branch, .. } => (
                url.path().len() > 1 && git::branch_is_valid(branch),
                branch.clone(),
            ),
            SourceSpec::Confluence { space, .. } => {
                (confluence::space_is_valid(space), String::new())
            }
            SourceSpec::SharePoint { .. } => (false, String::new()),
        };
        if !named || !(self.reader.seams.is_mapped(&spec) || address::leads_outside(&url).await) {
            return Err(invalid);
        }
        if let Some(name) = &credential {
            let host = url.host_str().unwrap_or_default();
            credentials::check(&self.reader.pool, name, &spec, host).await?;
        }
        // spec: ordin-desktop/components/TeamKnowledgeServer#TKN_SOURCES_TOO_MANY
        let key = key_of(&url, &spec);
        let held = store::sources(&self.reader.pool, Some(team)).await?;
        let again = |s: &Source| s.key == key && branch_of(&s.view.spec) == branch;
        if held.len() >= SOURCES && !held.iter().any(again) {
            return Err(TeamKnowledgeError::Own("TKN_SOURCES_TOO_MANY"));
        }
        let stated_by = match origin {
            CallOrigin::PairedDesktop { computer_name, .. } => computer_name.as_str(),
            CallOrigin::LocalScreens => "",
        };
        let id = store::add_source(
            &self.reader.pool,
            team,
            store::NewSource {
                spec: &spec,
                key: &key,
                branch: &branch,
                credential: credential.as_deref(),
                stated_by,
            },
        )
        .await?;
        self.record(team, origin, stated_by, id).await?;
        let source = self.source(team, id).await?;
        drop(self.reader.look(&source, true));
        Ok(source.view)
    }

    async fn record(
        &self,
        team: TeamId,
        origin: &CallOrigin,
        author: &str,
        id: KnowledgeSourceId,
    ) -> Result<(), TeamKnowledgeError> {
        self.team
            .record_activity(
                team,
                origin,
                TeamFunction::Knowledge,
                author,
                &[TeamItemId(id.0)],
            )
            .await?;
        Ok(())
    }

    /// `team_knowledge.remove_source`: everything read from it is gone when this answers.
    // spec: ordin-desktop/components/TeamKnowledgeServer#team_knowledge.remove_source
    pub async fn remove_source(
        &self,
        team: TeamId,
        origin: &CallOrigin,
        id: KnowledgeSourceId,
    ) -> Result<(), TeamKnowledgeError> {
        self.allow(team, origin, TeamRole::Owner).await?;
        let source = self.source(team, id).await?;
        if !store::remove_source(&self.reader.pool, team, id).await? {
            return Err(TeamKnowledgeError::Own("TKN_SOURCE_UNKNOWN"));
        }
        self.reader.drop_source(&source);
        let author = match origin {
            CallOrigin::PairedDesktop { computer_name, .. } => computer_name.as_str(),
            CallOrigin::LocalScreens => "",
        };
        self.record(team, origin, author, id).await
    }

    /// `team_knowledge.set_nightly_check`.
    // spec: ordin-desktop/components/TeamKnowledgeServer#team_knowledge.set_nightly_check
    pub async fn set_nightly_check(
        &self,
        team: TeamId,
        origin: &CallOrigin,
        on: bool,
    ) -> Result<(), TeamKnowledgeError> {
        self.allow(team, origin, TeamRole::Owner).await?;
        store::set_nightly(&self.reader.pool, team, on).await?;
        Ok(())
    }

    // ---- the server's own credentials: `setup source-credential` only ----

    /// Keeps a token for the sources of one kind at one host.
    // spec: ordin-desktop/components/TeamKnowledgeServer#TKN-BD-1
    pub async fn add_credential(
        &self,
        credential: SourceCredential,
        token: Zeroizing<String>,
    ) -> Result<(), TeamKnowledgeError> {
        let host = Url::parse(&format!("https://{}", credential.host)).ok();
        let plain = host
            .as_ref()
            .and_then(Url::host_str)
            .is_some_and(|h| h == credential.host);
        let sent =
            (1..=4_096).contains(&token.len()) && token.bytes().all(|b| b.is_ascii_graphic());
        if !credentials::name_is_valid(&credential.name) || !plain || !sent {
            return Err(TeamKnowledgeError::Own("SVC_INPUT_INVALID"));
        }
        self.reader
            .tokens
            .put(&credential.name, token)
            .await
            .map_err(TeamKnowledgeError::Own)?;
        credentials::put(&self.reader.pool, &credential).await?;
        Ok(())
    }

    pub async fn credentials(&self) -> Result<Vec<SourceCredential>, TeamKnowledgeError> {
        Ok(credentials::list(&self.reader.pool).await?)
    }

    /// `false` when there is none of the name.
    pub async fn remove_credential(&self, name: &str) -> Result<bool, TeamKnowledgeError> {
        if !credentials::remove(&self.reader.pool, name).await? {
            return Ok(false);
        }
        self.reader
            .tokens
            .remove(name)
            .await
            .map_err(TeamKnowledgeError::Own)?;
        Ok(true)
    }

    // ---- the nightly check (Internal Logic 7) ----

    /// Looks at every source of the teams that switched the nightly check on, one after another, and
    /// lists each one whole, so that a deleted page or a lifted restriction is seen too.
    #[doc(hidden)]
    pub async fn check_all(&self) {
        let Ok(sources) = store::sources(&self.reader.pool, None).await else {
            return;
        };
        for source in sources {
            let mut look = self.reader.look(&source, true);
            let _ = look.wait_for(|stage: &Stage| stage.is_final()).await;
        }
    }

    pub async fn run_nightly(self: Arc<Self>, stop: CancellationToken) {
        loop {
            let wait = until_nightly(Local::now());
            tokio::select! {
                () = stop.cancelled() => return,
                () = tokio::time::sleep(wait) => {}
            }
            tokio::select! {
                () = stop.cancelled() => return,
                () = self.check_all() => {}
            }
        }
    }
}

/// The time until the next 02:00. A day whose clock skips 02:00 is checked the day after.
fn until_nightly(now: DateTime<Local>) -> Duration {
    let at = NaiveTime::from_hms_opt(NIGHTLY_HOUR, 0, 0).unwrap_or_default();
    (0..3)
        .filter_map(|days| {
            let day = now.date_naive() + chrono::Days::new(days);
            day.and_time(at).and_local_timezone(Local).earliest()
        })
        .find(|next| *next > now)
        .and_then(|next| {
            (next.with_timezone(&Utc) - now.with_timezone(&Utc))
                .to_std()
                .ok()
        })
        .unwrap_or(Duration::from_secs(24 * 3600))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_next_nightly_check_is_within_two_days_and_at_two() {
        let now = Local::now();
        let next = now + until_nightly(now);
        assert!(next > now && next - now <= chrono::Duration::hours(50));
        assert_eq!(next.format("%H:%M").to_string(), "02:00");
    }

    #[test]
    fn a_source_is_named_by_its_host_and_path() {
        let git = SourceSpec::Git {
            url: "https://GitHub.com/acme/platform-docs.git".into(),
            branch: "main".into(),
        };
        let url = address_of(&git).expect("an address");
        assert_eq!(key_of(&url, &git), "github.com/acme/platform-docs");
        let space = SourceSpec::Confluence {
            site: "https://acme.atlassian.net".into(),
            space: "OPS".into(),
        };
        let url = address_of(&space).expect("an address");
        assert_eq!(key_of(&url, &space), "acme.atlassian.net/OPS");
    }
}
