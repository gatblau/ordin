//! `setup backup` and `setup restore FILE` (TeamServer.md Internal Logic 12, OrdinServer.md SRV-PG-1).
//!
//! A backup is two files of one name in `ORDIN_TEAM_BACKUP_DIR`: `<name>.dump`, a
//! `pg_dump --format=custom` of the whole database, and `<name>.files.tar`, the shared files and the
//! organisation profile's files. The name holds the time and each team's revision, read in the very
//! snapshot the dump is taken from. The backup is made by the command itself, server running or not.

use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::process::Stdio;

use ordin_localisation::id;
use ordin_types::time::Timestamp;
use sha2::{Digest, Sha256};

use crate::data_root;
use crate::env::{ServerEnv, ToolConnection};
use crate::error::ServerError;
use crate::setup::Say;
use crate::{run, team};

/// The organisation profile's files under the data root (OrganisationProfile.md OP-PG-3).
const PROFILE_FILES: [&str; 3] = [
    "installer.json",
    "profile/active.json",
    "profile/active.jws",
];
/// Where each part sits in the archive.
const FILES: &str = "files";
const DATA: &str = "data";

/// A backup or restore that fails (a missing or refusing client program, an unreadable file): exit 70
/// and a sentence, with no code.
// spec: ordin-desktop/components/OrdinServer#SRV-WR-7
fn failed(message: impl Into<String>) -> ServerError {
    ServerError::unexpected(message)
}

fn connection() -> Result<ToolConnection, ServerError> {
    ToolConnection::read()?.ok_or_else(ServerError::team_database_not_set)
}

// spec: ordin-desktop/components/TeamServer#ORDIN_TEAM_BACKUP_DIR
pub async fn backup(mut env: ServerEnv) -> Result<Vec<String>, ServerError> {
    let tools = connection()?;
    let url = env.team_database_url.take();
    let store = run::open_datastore(&env, url).await?;
    let outcome = write_backup(&env, &store, &tools).await;
    store.close().await;
    let file = outcome?;
    let say = Say(team::messages().await?);
    let file = file.display().to_string();
    Ok(vec![
        say.line(id::SERVER_SETUP_BACKUP_DONE, &[("file", &file)])
    ])
}

async fn write_backup(
    env: &ServerEnv,
    store: &ordin_journal::Datastore,
    tools: &ToolConnection,
) -> Result<PathBuf, ServerError> {
    let pool = store
        .postgres()
        .ok_or_else(ServerError::team_database_not_set)?;
    let unreadable = |_: sqlx::Error| failed("The team's database cannot be read.");
    let mut tx = pool.begin().await.map_err(unreadable)?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
        .execute(&mut *tx)
        .await
        .map_err(unreadable)?;
    let set_up: bool =
        sqlx::query_scalar("SELECT to_regclass('team_core.team_revisions') IS NOT NULL")
            .fetch_one(&mut *tx)
            .await
            .map_err(unreadable)?;
    if !set_up {
        return Err(ServerError::not_set_up());
    }
    let revisions: Vec<i64> = sqlx::query_scalar(
        "SELECT r.revision FROM team_core.team_revisions r \
         JOIN team_core.teams t ON t.team_id = r.team_id ORDER BY t.name",
    )
    .fetch_all(&mut *tx)
    .await
    .map_err(unreadable)?;
    let snapshot: String = sqlx::query_scalar("SELECT pg_export_snapshot()")
        .fetch_one(&mut *tx)
        .await
        .map_err(unreadable)?;

    let dir = &env.team_backup_dir;
    let unwritable = |_| failed(format!("{} cannot be written.", dir.display()));
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)
        .map_err(unwritable)?;
    let name = backup_name(Timestamp::now(), &revisions);
    let (dump, archive) = (
        dir.join(format!("{name}.dump")),
        dir.join(format!("{name}.files.tar")),
    );
    let (dump_part, archive_part) = (
        dir.join(format!("{name}.dump.part")),
        dir.join(format!("{name}.files.tar.part")),
    );
    let written = async {
        // The database first: a file's row is written after the file, so every file the dump names is
        // in the store when the archive is made.
        let out = create_private(&dump_part).map_err(unwritable)?;
        let format = "--format=custom";
        let snapshot = format!("--snapshot={snapshot}");
        let dumped = out.try_clone().map_err(unwritable)?;
        run_tool("pg_dump", &[format, &snapshot], out.into(), tools).await?;
        blocking(move || {
            dumped
                .sync_all()
                .map_err(|_| failed("The backup cannot be written."))
        })
        .await?;
        let out = create_private(&archive_part).map_err(unwritable)?;
        let (files, data) = (env.team.file_store.clone(), env.data_dir.clone());
        blocking(move || pack(out, &files, &data)).await?;
        // The dump takes its name last: a `.dump` always has its archive beside it.
        std::fs::rename(&archive_part, &archive).map_err(unwritable)?;
        std::fs::rename(&dump_part, &dump).map_err(unwritable)
    }
    .await;
    // The snapshot lives as long as this transaction.
    let _ = tx.rollback().await;
    if let Err(e) = written {
        for part in [&dump_part, &archive_part] {
            let _ = std::fs::remove_file(part);
        }
        return Err(e);
    }
    tracing::info!(
        component = "server",
        teams = revisions.len(),
        "backup_written"
    );
    Ok(dump)
}

/// `ordin-team-<UTC time>-r<revision>…`, one revision per team in name order. A file name is limited to
/// 255 bytes, so past 160 the rest of the teams are left out of the name (not of the backup).
fn backup_name(at: Timestamp, revisions: &[i64]) -> String {
    let mut name = format!("ordin-team-{}", at.0.format("%Y%m%dT%H%M%S%3fZ"));
    for revision in revisions {
        if name.len() > 160 {
            break;
        }
        name.push_str(&format!("-r{revision}"));
    }
    name
}

/// A new file only this user can read: a backup holds everything the teams share.
fn create_private(path: &Path) -> std::io::Result<File> {
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, ServerError> + Send + 'static,
) -> Result<T, ServerError> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|_| failed("The backup's files could not be handled."))?
}

/// Runs a PostgreSQL client program. The database's password goes in its environment, never on its
/// command line, where every user of the computer could read it.
async fn run_tool(
    program: &str,
    args: &[&str],
    out: Stdio,
    tools: &ToolConnection,
) -> Result<(), ServerError> {
    let mut command = tokio::process::Command::new(program);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(out)
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    connect_to(&mut command, tools);
    // Not `Command::output`, which takes standard output for itself and would leave the dump empty.
    let child = command.spawn().map_err(|e| not_run(program, &e))?;
    let output = child
        .wait_with_output()
        .await
        .map_err(|e| not_run(program, &e))?;
    if output.status.success() {
        return Ok(());
    }
    Err(tool_failed(program, &output.stderr))
}

/// The database's address on the command line, its password in the environment.
fn connect_to(command: &mut tokio::process::Command, tools: &ToolConnection) {
    command
        .arg(format!("--dbname={}", tools.address))
        .arg("--no-password");
    if let Some(password) = &tools.password {
        command.env("PGPASSWORD", password.as_str());
    }
}

fn not_run(program: &str, error: &std::io::Error) -> ServerError {
    match error.kind() {
        std::io::ErrorKind::NotFound => failed(format!(
            "{program} was not found. Install the PostgreSQL 18 client programs, then run this again."
        )),
        _ => failed(format!("{program} could not be run.")),
    }
}

/// The last line a program wrote on standard error.
fn tool_failed(program: &str, stderr: &[u8]) -> ServerError {
    let said = String::from_utf8_lossy(stderr);
    let said = said.lines().rfind(|line| !line.trim().is_empty());
    failed(said.map_or_else(
        || format!("{program} failed."),
        |line| format!("{program} failed: {}", line.trim()),
    ))
}

// ---------------------------------------------------------------- the archive

fn pack(out: File, files: &Path, data: &Path) -> Result<(), ServerError> {
    let unreadable = |_| failed(format!("{} cannot be read.", files.display()));
    let mut archive = tar::Builder::new(out);
    let teams = match std::fs::read_dir(files) {
        Ok(teams) => teams.collect::<Result<Vec<_>, _>>().map_err(unreadable)?,
        // No file was ever shared.
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(e) => return Err(unreadable(e)),
    };
    for team in teams.iter().filter(|team| team.path().is_dir()) {
        for file in std::fs::read_dir(team.path()).map_err(unreadable)? {
            let file = file.map_err(unreadable)?;
            let inside = Path::new(FILES)
                .join(team.file_name())
                .join(file.file_name());
            // An upload still being written has another name.
            if stored_file(&inside).is_none() {
                continue;
            }
            match archive.append_path_with_name(file.path(), &inside) {
                Ok(()) => {}
                // The daily retention removed it meanwhile: nothing refers to it any more.
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(unreadable(e)),
            }
        }
    }
    for name in PROFILE_FILES {
        let path = data.join(name);
        if path.is_file() {
            archive
                .append_path_with_name(&path, Path::new(DATA).join(name))
                .map_err(|_| failed(format!("{} cannot be read.", path.display())))?;
        }
    }
    let unwritable = |_| failed("The backup's files cannot be written.");
    let out = archive.into_inner().map_err(unwritable)?;
    out.sync_all().map_err(unwritable)
}

/// `files/<team id>/<sha-256>`: the team's folder and the hash, and nothing else.
fn stored_file(inside: &Path) -> Option<(String, String)> {
    let parts: Vec<&str> = inside.iter().map(|p| p.to_str()).collect::<Option<_>>()?;
    let [FILES, team, sha] = parts[..] else {
        return None;
    };
    let team = team.parse::<ordin_types::TeamId>().ok()?.to_string();
    let hash = sha.len() == 64 && sha.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
    hash.then(|| (team, sha.to_owned()))
}

/// Puts the archive's files back. A shared file is named by its hash, so one already there is the same
/// file; none is deleted. Every entry is checked, and anything a backup would not hold is refused.
/// Only the part whose folder is given is written.
fn unpack(archive: &Path, files: Option<&Path>, data: Option<&Path>) -> Result<(), ServerError> {
    let damaged = || failed(format!("{} is not a whole backup.", archive.display()));
    let file = File::open(archive).map_err(|_| {
        failed(format!(
            "{} cannot be read. It belongs beside the .dump file.",
            archive.display()
        ))
    })?;
    let mut archive = tar::Archive::new(file);
    for entry in archive.entries().map_err(|_| damaged())? {
        let mut entry = entry.map_err(|_| damaged())?;
        if !entry.header().entry_type().is_file() {
            return Err(damaged());
        }
        let inside = entry.path().map_err(|_| damaged())?.into_owned();
        let (target, sha) = match stored_file(&inside) {
            Some((team, sha)) => (files.map(|files| files.join(team).join(&sha)), Some(sha)),
            None => {
                let name = PROFILE_FILES
                    .into_iter()
                    .find(|name| inside == Path::new(DATA).join(name))
                    .ok_or_else(damaged)?;
                (data.map(|data| data.join(name)), None)
            }
        };
        let Some(target) = target else {
            continue;
        };
        put(&mut entry, &target, sha.as_deref())
            .map_err(|_| failed(format!("{} cannot be written.", target.display())))?
            .then_some(())
            .ok_or_else(damaged)?;
    }
    Ok(())
}

/// Writes one file under another name, then renames it. `false`: its content is not what its name says.
fn put(from: &mut impl Read, target: &Path, sha: Option<&str>) -> std::io::Result<bool> {
    if let Some(dir) = target.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let part = target.with_extension("part");
    let mut out = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&part)?;
    let mut digest = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = from.read(&mut buf)?;
        if n == 0 {
            break;
        }
        digest.update(&buf[..n]);
        out.write_all(&buf[..n])?;
    }
    out.sync_all()?;
    let digest: [u8; 32] = digest.finalize().into();
    if sha.is_some_and(|sha| ordin_types::num::Sha256Hex::from_digest(&digest).0 != sha) {
        std::fs::remove_file(&part)?;
        return Ok(false);
    }
    std::fs::rename(&part, target)?;
    Ok(true)
}

// ---------------------------------------------------------------- restore

/// Begins the restore's transaction and drops everything in the database that belongs to the server's
/// own database user. The dump drops only what it names, so what a later version added would stay and
/// stop either the restore (a new table that refers to an old one) or the next start (a step that
/// creates it again). What another user owns, and what an extension brought, is left alone.
// spec: ordin-desktop/components/TeamServer#TS-WR-5
const BEGIN_EMPTY: &str = include_str!("sql/restore_begin.sql");

/// Replaces the database's content with the dump's, in one transaction: `pg_restore` writes the dump as
/// a script, which `psql` runs between `BEGIN` and `COMMIT`. `COMMIT` is sent only once the whole
/// script was written, so a damaged dump ends the session without it and changes nothing.
async fn replace_database(dump: &Path, tools: &ToolConnection) -> Result<(), ServerError> {
    use tokio::io::AsyncWriteExt as _;
    let mut reader = tokio::process::Command::new("pg_restore")
        .args([
            "--clean",
            "--if-exists",
            "--no-owner",
            "--no-privileges",
            "--exit-on-error",
            "--file=-",
        ])
        .arg(dump)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| not_run("pg_restore", &e))?;
    let mut command = tokio::process::Command::new("psql");
    command
        .args(["--no-psqlrc", "--quiet", "--set=ON_ERROR_STOP=1"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    connect_to(&mut command, tools);
    let mut writer = command.spawn().map_err(|e| not_run("psql", &e))?;
    let (Some(mut script), Some(mut session)) = (reader.stdout.take(), writer.stdin.take()) else {
        return Err(failed("The backup cannot be read."));
    };
    // Both programs' standard error is read while the script flows, so neither waits on a full pipe.
    let feed = async move {
        let fed: std::io::Result<()> = async {
            session.write_all(BEGIN_EMPTY.as_bytes()).await?;
            tokio::io::copy(&mut script, &mut session).await?;
            Ok(())
        }
        .await;
        // Closed here, so that `pg_restore` ends when `psql` ended first.
        drop(script);
        let read = reader.wait_with_output().await;
        if fed.is_ok() && matches!(&read, Ok(out) if out.status.success()) {
            let _ = session.write_all(b"\nCOMMIT;\n").await;
        }
        let _ = session.shutdown().await;
        drop(session);
        (fed, read)
    };
    let ((fed, read), written) = tokio::join!(feed, writer.wait_with_output());
    let written = written.map_err(|e| not_run("psql", &e))?;
    let read = read.map_err(|e| not_run("pg_restore", &e))?;
    // The whole script went out, so the reader's failure is its own: a dump cut short, whose script
    // ends in the middle of a statement and makes `psql` fail too. Otherwise `psql` stopped first.
    if fed.is_ok() && !read.status.success() {
        return Err(tool_failed("pg_restore", &read.stderr));
    }
    if fed.is_err() || !written.status.success() {
        return Err(tool_failed("psql", &written.stderr));
    }
    Ok(())
}

/// Refused while a server runs on this data directory (`SERVER_ALREADY_RUNNING`). The database is
/// replaced in one transaction: a restore that fails leaves it as it was.
pub async fn restore(env: ServerEnv, dump: &Path) -> Result<Vec<String>, ServerError> {
    let _lock = data_root::lock(&env.data_dir)?;
    let tools = connection()?;
    let name = dump
        .to_str()
        .and_then(|name| name.strip_suffix(".dump"))
        .ok_or_else(|| failed("Give the backup's .dump file."))?;
    let archive = PathBuf::from(format!("{name}.files.tar"));
    if !dump.is_file() {
        return Err(failed(format!("{} cannot be read.", dump.display())));
    }
    let (from, files) = (archive.clone(), env.team.file_store.clone());
    blocking(move || unpack(&from, Some(&files), None)).await?;
    // The next start sends every desktop `reset` on its first stream since this time. Written before the
    // database changes: a needless `reset` is harmless, a missing one is not.
    std::fs::write(
        data_root::restored_mark(&env.data_dir),
        Timestamp::now().to_wire(),
    )
    .map_err(|_| failed(format!("{} cannot be written.", env.data_dir.display())))?;
    replace_database(dump, &tools).await?;
    let data = env.data_dir.clone();
    blocking(move || unpack(&archive, None, Some(&data))).await?;
    tracing::info!(component = "server", "backup_restored");
    let say = Say(team::messages().await?);
    let file = dump.display().to_string();
    Ok(vec![
        say.line(id::SERVER_SETUP_RESTORE_DONE, &[("file", &file)])
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ordin-backup-{}", ordin_types::TeamId::new()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn archive_of(path: &Path, inside: &str, content: &[u8]) {
        let mut archive = tar::Builder::new(File::create(path).unwrap());
        let mut header = tar::Header::new_gnu();
        header.set_size(content.len() as u64);
        header.set_mode(0o600);
        if inside.len() > 100 {
            archive.append_data(&mut header, inside, content).unwrap();
            archive.into_inner().unwrap();
            return;
        }
        // Written past `set_path`, which refuses `..` itself.
        header.as_gnu_mut().unwrap().name[..inside.len()].copy_from_slice(inside.as_bytes());
        header.set_cksum();
        archive.append(&header, content).unwrap();
        archive.into_inner().unwrap();
    }

    #[test]
    fn the_name_holds_the_time_and_each_teams_revision() {
        let at = Timestamp::from_unix_millis(1_798_099_200_000).unwrap();
        let name = backup_name(at, &[20, 5]);
        assert!(name.starts_with("ordin-team-20261224T"), "{name}");
        assert!(name.ends_with("Z-r20-r5"), "{name}");
        assert!(backup_name(at, &[i64::MAX; 500]).len() < 200);
    }

    #[test]
    fn files_come_back_as_they_were_packed() {
        let dir = temp();
        let (store, data) = (dir.join("store"), dir.join("data"));
        let team = ordin_types::TeamId::new().to_string();
        let sha: String = Sha256::digest(b"abc")
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        std::fs::create_dir_all(store.join(&team)).unwrap();
        std::fs::write(store.join(&team).join(&sha), b"abc").unwrap();
        std::fs::write(store.join(&team).join("upload.part"), b"ab").unwrap();
        std::fs::create_dir_all(data.join("profile")).unwrap();
        std::fs::write(data.join("profile/active.json"), b"{}").unwrap();
        std::fs::write(data.join("secrets"), b"never packed").unwrap();
        let archive = dir.join("a.tar");
        pack(File::create(&archive).unwrap(), &store, &data).unwrap();

        let (store2, data2) = (dir.join("store2"), dir.join("data2"));
        unpack(&archive, Some(&store2), None).unwrap();
        assert!(!data2.exists());
        unpack(&archive, None, Some(&data2)).unwrap();
        assert_eq!(
            std::fs::read(store2.join(&team).join(&sha)).unwrap(),
            b"abc"
        );
        assert!(!store2.join(&team).join("upload.part").exists());
        assert_eq!(
            std::fs::read(data2.join("profile/active.json")).unwrap(),
            b"{}"
        );
        assert!(!data2.join("secrets").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn an_archive_that_is_no_backup_is_refused() {
        let dir = temp();
        let archive = dir.join("a.tar");
        let team = ordin_types::TeamId::new();
        for inside in [
            "../outside".to_owned(),
            "/tmp/outside".to_owned(),
            "data/ordin.lock".to_owned(),
            format!("files/{team}/../../outside"),
            // The right shape, with content its name does not match.
            format!("files/{team}/{}", "a".repeat(64)),
        ] {
            archive_of(&archive, &inside, b"x");
            let e = unpack(&archive, Some(&dir.join("s")), Some(&dir.join("d"))).unwrap_err();
            assert!(
                e.message.ends_with("is not a whole backup."),
                "{inside}: {e}"
            );
        }
        assert!(!dir.join("outside").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
