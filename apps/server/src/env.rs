//! The environment, read once at start and never re-read (OrdinServer.md *Shared Context* ›
//! *Environment variables read*; Internal Logic 1).
//!
//! This build reads the variables every profile shares and the team profile's database
//! (Configuration.md CFG-TS-1). The personal and agent profiles' variables join when their
//! compositions are built (plan 48 FU-001).

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use ordin_journal::DatabaseUrl;

use crate::error::{ServerError, SERVER_ENV_INVALID};

/// The team profile's database is read here because the program opens the one datastore before it
/// reads the server profile (Internal Logic 4).
// spec: ordin-desktop/components/OrdinServer#SRV-PG-1
// spec: ordin-desktop/components/OrdinServer#SRV-WR-2
#[derive(Debug)]
pub struct ServerEnv {
    pub data_dir: PathBuf,
    pub log_level: tracing::Level,
    /// The team profile's PostgreSQL database; `None` → SQLite under the data root.
    pub team_database_url: Option<DatabaseUrl>,
    /// The Team Server's retention, file store and largest file (CFG-TS-1).
    #[cfg(feature = "team-profile")]
    pub team: ordin_team_server::TeamServerConfig,
    /// Where `setup backup` writes (CFG-TS-1).
    #[cfg(feature = "team-profile")]
    pub team_backup_dir: PathBuf,
    /// Set by systemd: where `READY=1`, `WATCHDOG=1` and `STOPPING=1` go.
    #[cfg(feature = "team-profile")]
    pub notify_socket: Option<OsString>,
    /// `WATCHDOG_USEC` is set: systemd expects the watchdog signal.
    #[cfg(feature = "team-profile")]
    pub watchdog: bool,
    /// The three values `server_secret_backend` chooses from, kept as read.
    #[cfg(feature = "team-profile")]
    pub dbus_session_bus_address: Option<String>,
    #[cfg(feature = "team-profile")]
    pub secrets_key_file: Option<PathBuf>,
    #[cfg(feature = "team-profile")]
    pub secrets_key_credential: Option<PathBuf>,
}

impl ServerEnv {
    pub fn read() -> Result<ServerEnv, ServerError> {
        ServerEnv::read_from(|name| std::env::var_os(name))
    }

    /// `read` over any source of variables; an empty value counts as unset.
    pub fn read_from(var: impl Fn(&str) -> Option<OsString>) -> Result<ServerEnv, ServerError> {
        let get = |name: &str| var(name).filter(|v| !v.is_empty());

        let data_dir = match get("ORDIN_DATA_DIR") {
            Some(dir) => PathBuf::from(dir),
            None => match (get("XDG_DATA_HOME"), get("HOME")) {
                (Some(xdg), _) => PathBuf::from(xdg).join("ordin"),
                (None, Some(home)) => PathBuf::from(home).join(".local/share/ordin"),
                (None, None) => return Err(invalid("ORDIN_DATA_DIR")),
            },
        };
        if !data_dir.is_absolute() {
            return Err(invalid("ORDIN_DATA_DIR"));
        }

        let level = get("ORDIN_LOG_LEVEL");
        let level = match level.as_deref().map(|v| v.to_str()) {
            Some(None) => return Err(log_level_invalid()),
            Some(Some(raw)) => Some(raw),
            None => None,
        };
        let log_level = ordin_types::log::level_from_env(level).map_err(|_| log_level_invalid())?;

        // spec: ordin-desktop/cross-cutting/Configuration#CFG-TS-1
        let team_database_url = team_database_url(&get)?.map(DatabaseUrl::new);
        #[cfg(feature = "team-profile")]
        let team_backup_dir = get("ORDIN_TEAM_BACKUP_DIR")
            .map_or_else(|| data_dir.join("team-backups"), PathBuf::from);

        // spec: ordin-desktop/cross-cutting/Configuration#CFG-TS-1
        #[cfg(feature = "team-profile")]
        let mut team = ordin_team_server::TeamServerConfig::from_vars(
            &data_dir,
            ordin_team_knowledge::TEAM_RESULT_MAX_BYTES,
            |name| get(name).and_then(|v| v.into_string().ok()),
        );
        // No larger file fits the wire.
        // spec: ordin-desktop/components/ServiceApi#SVC-WR-1
        #[cfg(feature = "team-profile")]
        {
            team.max_file_bytes = team
                .max_file_bytes
                .min(ordin_service_api::MAX_TEAM_FILE_BYTES as u64);
        }

        Ok(ServerEnv {
            data_dir,
            log_level,
            team_database_url,
            #[cfg(feature = "team-profile")]
            team,
            #[cfg(feature = "team-profile")]
            team_backup_dir,
            #[cfg(feature = "team-profile")]
            notify_socket: get("NOTIFY_SOCKET"),
            #[cfg(feature = "team-profile")]
            watchdog: get("WATCHDOG_USEC").is_some(),
            #[cfg(feature = "team-profile")]
            dbus_session_bus_address: get("DBUS_SESSION_BUS_ADDRESS")
                .and_then(|v| v.into_string().ok()),
            #[cfg(feature = "team-profile")]
            // spec: ordin-desktop/components/OrdinServer#SRV-WR-8
            secrets_key_file: get("ORDIN_SECRETS_KEY_FILE").map(PathBuf::from),
            #[cfg(feature = "team-profile")]
            secrets_key_credential: get("ORDIN_SECRETS_KEY_CREDENTIAL").map(PathBuf::from),
        })
    }
}

/// The URL file's content with one trailing newline trimmed; the URL is never printed or logged.
fn url_from_file(path: &Path) -> Result<String, ServerError> {
    let name = "ORDIN_TEAM_DATABASE_URL_FILE";
    let mut text = std::fs::read_to_string(path).map_err(|_| invalid(name))?;
    if text.ends_with('\n') {
        text.pop();
        if text.ends_with('\r') {
            text.pop();
        }
    }
    if text.is_empty() {
        return Err(invalid(name));
    }
    Ok(text)
}

fn team_database_url(
    get: &impl Fn(&str) -> Option<OsString>,
) -> Result<Option<String>, ServerError> {
    match get("ORDIN_TEAM_DATABASE_URL_FILE") {
        Some(file) => url_from_file(Path::new(&file)).map(Some),
        None => get("ORDIN_TEAM_DATABASE_URL")
            .map(|url| {
                url.into_string()
                    .map_err(|_| invalid("ORDIN_TEAM_DATABASE_URL"))
            })
            .transpose(),
    }
}

/// The team database as `pg_dump` and `pg_restore` are given it: the address without its password, and
/// the password apart. Read only by `setup backup` and `setup restore`; a running server keeps neither.
#[cfg(feature = "team-profile")]
pub struct ToolConnection {
    pub address: String,
    pub password: Option<zeroize::Zeroizing<String>>,
}

#[cfg(feature = "team-profile")]
impl ToolConnection {
    pub fn read() -> Result<Option<ToolConnection>, ServerError> {
        team_database_url(&|name| std::env::var_os(name).filter(|v| !v.is_empty()))?
            .map(|url| ToolConnection::from_url(&zeroize::Zeroizing::new(url)))
            .transpose()
    }

    fn from_url(url: &str) -> Result<ToolConnection, ServerError> {
        let bad = || invalid("ORDIN_TEAM_DATABASE_URL");
        let mut address = url::Url::parse(url).map_err(|_| bad())?;
        // `form_urlencoded` undoes the percent-encoding; `+`, `&` and `=` stand for themselves here.
        let mut password = address.password().map(|raw| {
            let raw = raw
                .replace('+', "%2B")
                .replace('&', "%26")
                .replace('=', "%3D");
            url::form_urlencoded::parse(raw.as_bytes())
                .map(|(text, _)| text.into_owned())
                .collect::<String>()
        });
        address.set_password(None).map_err(|()| bad())?;
        // The program's own driver knows names the PostgreSQL programs do not.
        let mut options = Vec::new();
        for (name, value) in address.query_pairs() {
            let name = match &*name {
                "password" => {
                    password = Some(value.into_owned());
                    continue;
                }
                "statement-cache-capacity" => continue,
                "ssl-mode" => "sslmode",
                "ssl-root-cert" | "ssl-ca" => "sslrootcert",
                "ssl-cert" => "sslcert",
                "ssl-key" => "sslkey",
                other => other,
            };
            options.push((name.to_owned(), value.into_owned()));
        }
        address.set_query(None);
        // Written as `%20`, not `+`, which the PostgreSQL programs read as a plus sign.
        if !options.is_empty() {
            let query = url::form_urlencoded::Serializer::new(String::new())
                .extend_pairs(options)
                .finish()
                .replace('+', "%20");
            address.set_query(Some(&query));
        }
        Ok(ToolConnection {
            address: address.into(),
            password: password.map(zeroize::Zeroizing::new),
        })
    }
}

fn invalid(name: &str) -> ServerError {
    ServerError::named(SERVER_ENV_INVALID, format!("{name} is not valid."))
}

fn log_level_invalid() -> ServerError {
    ServerError::named(
        SERVER_ENV_INVALID,
        "ORDIN_LOG_LEVEL must be error, warn, info or debug.",
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn read(vars: &[(&str, &str)]) -> Result<ServerEnv, ServerError> {
        let map: HashMap<String, OsString> = vars
            .iter()
            .map(|(k, v)| (k.to_string(), OsString::from(v)))
            .collect();
        ServerEnv::read_from(|name| map.get(name).cloned())
    }

    #[test]
    fn data_dir_defaults_follow_xdg_then_home() {
        let env = read(&[("XDG_DATA_HOME", "/x"), ("HOME", "/h")]).unwrap();
        assert_eq!(env.data_dir, PathBuf::from("/x/ordin"));
        let env = read(&[("HOME", "/h")]).unwrap();
        assert_eq!(env.data_dir, PathBuf::from("/h/.local/share/ordin"));
        let env = read(&[("ORDIN_DATA_DIR", "/d"), ("HOME", "/h")]).unwrap();
        assert_eq!(env.data_dir, PathBuf::from("/d"));
    }

    #[test]
    fn no_data_dir_at_all_is_invalid() {
        let e = read(&[]).unwrap_err();
        assert_eq!(e.code, SERVER_ENV_INVALID);
        let e = read(&[("ORDIN_DATA_DIR", "relative")]).unwrap_err();
        assert_eq!(
            e.line(),
            "error[SERVER_ENV_INVALID]: ORDIN_DATA_DIR is not valid."
        );
    }

    #[test]
    fn log_level_is_checked() {
        let env = read(&[("HOME", "/h")]).unwrap();
        assert_eq!(env.log_level, tracing::Level::INFO);
        let env = read(&[("HOME", "/h"), ("ORDIN_LOG_LEVEL", "debug")]).unwrap();
        assert_eq!(env.log_level, tracing::Level::DEBUG);
        let e = read(&[("HOME", "/h"), ("ORDIN_LOG_LEVEL", "loud")]).unwrap_err();
        assert_eq!(
            e.line(),
            "error[SERVER_ENV_INVALID]: ORDIN_LOG_LEVEL must be error, warn, info or debug."
        );
    }

    #[cfg(feature = "team-profile")]
    #[test]
    fn the_tools_address_never_holds_the_password() {
        let of = |url| ToolConnection::from_url(url).unwrap();
        let c = of("postgres://ordin:p%40s+s%26w%3Dd@db:5433/teams?ssl-mode=require&statement-cache-capacity=0");
        assert_eq!(c.address, "postgres://ordin@db:5433/teams?sslmode=require");
        assert_eq!(c.password.unwrap().as_str(), "p@s+s&w=d");
        let c = of("postgres://ordin@db/teams?password=secret");
        assert_eq!(c.address, "postgres://ordin@db/teams");
        assert_eq!(c.password.unwrap().as_str(), "secret");
        assert!(of("postgres://ordin@db/teams").password.is_none());
    }

    #[test]
    fn database_url_file_wins_and_is_trimmed() {
        let dir = std::env::temp_dir().join(format!("ordin-env-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("url");
        std::fs::write(&file, "postgres://a@b/c\n").unwrap();
        let env = read(&[
            ("HOME", "/h"),
            ("ORDIN_TEAM_DATABASE_URL", "postgres://other"),
            ("ORDIN_TEAM_DATABASE_URL_FILE", file.to_str().unwrap()),
        ])
        .unwrap();
        // The URL itself is never printed: its Debug form is redacted.
        assert_eq!(
            format!("{:?}", env.team_database_url),
            "Some(DatabaseUrl(<redacted>))"
        );
        std::fs::write(&file, "\n").unwrap();
        let e = read(&[
            ("HOME", "/h"),
            ("ORDIN_TEAM_DATABASE_URL_FILE", file.to_str().unwrap()),
        ])
        .unwrap_err();
        assert_eq!(
            e.line(),
            "error[SERVER_ENV_INVALID]: ORDIN_TEAM_DATABASE_URL_FILE is not valid."
        );
        let e = read(&[
            ("HOME", "/h"),
            ("ORDIN_TEAM_DATABASE_URL_FILE", "/no/such/file"),
        ])
        .unwrap_err();
        assert_eq!(e.code, SERVER_ENV_INVALID);
        let _ = std::fs::remove_dir_all(dir);
    }
}
