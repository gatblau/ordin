//! Files of a team server (ServerConnector.md SC-TS-2): sent and fetched whole, as the commands
//! `team_sync.put_file` and `team_sync.get_file` carry them.

use std::path::{Path, PathBuf};
use std::time::Duration;

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use ordin_service_api::ServiceError;
use ordin_types::num::Sha256Hex;
use ordin_types::{BackendId, TeamId};
use serde_json::json;
use sha2::{Digest, Sha256};

use crate::error::ConnectorError;
use crate::ServerConnector;

const PER_CHUNK: Duration = Duration::from_secs(60);
const CHUNK_BYTES: u64 = 64 * 1024 * 1024;

/// Why a file was not carried.
#[derive(Debug)]
pub enum FileCallError {
    /// The file on this computer could not be read or written.
    Disk,
    /// The bytes that arrived are not the ones asked for.
    Changed,
    Refused(Box<ServiceError>),
    Connector(ConnectorError),
}

/// 60 s for each 64 MiB begun.
fn deadline(bytes: u64) -> Duration {
    PER_CHUNK * u32::try_from(bytes.div_ceil(CHUNK_BYTES).max(1)).unwrap_or(u32::MAX)
}

/// A name beside `to` that no other fetch uses.
fn beside(to: &Path) -> PathBuf {
    let mut name = to.file_name().unwrap_or_default().to_owned();
    name.push(format!(".{}.part", uuid::Uuid::new_v4().simple()));
    to.with_file_name(name)
}

impl ServerConnector {
    /// Sends the file at `path`, whose digest is `sha256`; a server that holds it already keeps its own.
    // spec: ordin-desktop/components/ServerConnector#SC-TS-2
    pub async fn upload(
        &self,
        backend: BackendId,
        team_id: TeamId,
        sha256: &Sha256Hex,
        path: &Path,
    ) -> Result<(), FileCallError> {
        let bytes = tokio::fs::read(path)
            .await
            .map_err(|_| FileCallError::Disk)?;
        let within = deadline(bytes.len() as u64);
        let input = json!({
            "team_id": team_id,
            "sha256": sha256,
            "bytes_b64": URL_SAFE_NO_PAD.encode(bytes),
        });
        self.send_named(backend, "team_sync.put_file", input, within)
            .await
            .map_err(FileCallError::Connector)?
            .map_err(FileCallError::Refused)?;
        Ok(())
    }

    /// Fetches the file with the digest `sha256` to `to`, which appears whole or not at all.
    // spec: ordin-desktop/components/ServerConnector#SC-TS-2
    pub async fn download(
        &self,
        backend: BackendId,
        team_id: TeamId,
        sha256: &Sha256Hex,
        to: &Path,
    ) -> Result<(), FileCallError> {
        // The size is not known before the answer, so the wait is that of the largest reply taken.
        let within = deadline(ordin_service_api::MAX_TEAM_FILE_BODY_BYTES as u64);
        let input = json!({ "team_id": team_id, "sha256": sha256 });
        let answer = self
            .send_named(backend, "team_sync.get_file", input, within)
            .await
            .map_err(FileCallError::Connector)?
            .map_err(FileCallError::Refused)?;
        let bytes = answer
            .get("bytes_b64")
            .and_then(|v| v.as_str())
            .and_then(|text| URL_SAFE_NO_PAD.decode(text).ok())
            .ok_or(FileCallError::Connector(ConnectorError::BadAnswer))?;
        let digest: String = Sha256::digest(&bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        if serde_json::to_value(sha256)
            .ok()
            .as_ref()
            .and_then(|v| v.as_str())
            != Some(&digest)
        {
            return Err(FileCallError::Changed);
        }
        let part = beside(to);
        let written = async {
            tokio::fs::write(&part, &bytes).await?;
            tokio::fs::rename(&part, to).await
        }
        .await;
        if written.is_err() {
            let _ = tokio::fs::remove_file(&part).await;
            return Err(FileCallError::Disk);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_deadline_is_a_minute_for_each_64_mib_begun() {
        assert_eq!(deadline(0), Duration::from_secs(60));
        assert_eq!(deadline(CHUNK_BYTES), Duration::from_secs(60));
        assert_eq!(deadline(CHUNK_BYTES + 1), Duration::from_secs(120));
    }
}
