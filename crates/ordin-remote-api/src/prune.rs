//! History pruning: ended pairings and old wrong-code attempts (RemoteApi.md *Data Model*,
//! SA-RECON-05).

use ordin_journal::{Datastore, PruneFailure, PruneParticipant, PruneRequest};

use crate::{RemoteApi, MODULE};

const FAILURE: PruneFailure = PruneFailure {
    code: "RAPI_DATASTORE",
};

// spec: ordin-desktop/components/RemoteApi#SA-RECON-05
#[async_trait::async_trait]
impl PruneParticipant for RemoteApi {
    fn module(&self) -> &'static str {
        MODULE
    }

    async fn prune(&self, store: &Datastore, request: &PruneRequest) -> Result<u64, PruneFailure> {
        let done = match store {
            Datastore::Sqlite(pool) => crate::store::prune_sqlite(pool, request.cutoff).await,
            Datastore::Postgres(pool) => crate::store::prune_postgres(pool, request.cutoff).await,
        };
        done.map_err(|_| FAILURE)
    }
}
