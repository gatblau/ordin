//! The connector boundary (RegisterService.md *Internal Logic* 13 and 14): in-process only, with no
//! Service API command and no tool. Imported text is stored as data and is never placed in an
//! instruction to a model.

use ordin_types::domain::register::{
    rules, ConnectorName, Element, ExternalLink, ExtraFieldDecl, Provenance, Relation,
};
use ordin_types::{ProposedDeletionId, RegisterItemId};
use serde_json::{json, Map, Value};

use crate::error::RegisterError;
use crate::model::{ExportItem, ImportBatch, ImportItem, ImportManifest, ImportRow, RejectedRow};
use crate::registers::Register;
use crate::store::{self, Columns, Event, Stored, Write};

/// Rows per transaction of an import.
const IMPORT_CHUNK: usize = 500;

enum Applied {
    Created,
    Updated,
    Conflict(RegisterItemId),
}

impl Register {
    /// Internal Logic 13.
    // spec: ordin-desktop/components/RegisterService#RGS_UNKNOWN_TYPE
    pub async fn import_change_set(
        &self,
        connector: ConnectorName,
        items: ImportBatch,
    ) -> Result<ImportManifest, RegisterError> {
        let _writer = self.inner.write.lock().await;
        let decls = self.declarations().await?;
        let provenance = Provenance::Connector {
            name: connector.clone(),
        };
        let mut manifest = ImportManifest {
            created: 0,
            updated: 0,
            conflicts: Vec::new(),
            rejected: Vec::new(),
        };
        for (chunk_at, chunk) in items.rows.chunks(IMPORT_CHUNK).enumerate() {
            let mut tx = store::begin(&self.inner.pool).await?;
            for (offset, row) in chunk.iter().enumerate() {
                let index = u32::try_from(chunk_at * IMPORT_CHUNK + offset).unwrap_or(u32::MAX);
                match self
                    .import_row(&mut tx, &connector, &provenance, row, &decls)
                    .await
                {
                    Ok(Applied::Created) => manifest.created += 1,
                    Ok(Applied::Updated) => manifest.updated += 1,
                    Ok(Applied::Conflict(id)) => manifest.conflicts.push(id),
                    Err(RegisterError::Store) => return Err(RegisterError::Store),
                    Err(error) => manifest.rejected.push(RejectedRow {
                        index,
                        reason: error.code().to_owned(),
                    }),
                }
            }
            tx.commit().await?;
        }
        self.withdraw_cards().await?;
        tracing::info!(
            register.action = "import",
            register.items = items.rows.len(),
            "register.import"
        );
        Ok(manifest)
    }

    async fn linked(
        &self,
        conn: &mut sqlx::SqliteConnection,
        connector: &ConnectorName,
        scope: &str,
        external_id: &str,
    ) -> Result<Option<RegisterItemId>, RegisterError> {
        let id: Option<(String,)> = sqlx::query_as("SELECT item_id FROM register_links WHERE register_id = ? AND connector = ? AND scope = ? AND external_id = ?")
            .bind(self.id.to_string())
            .bind(&connector.0)
            .bind(scope)
            .bind(external_id)
            .fetch_optional(conn)
            .await?;
        id.map(|(id,)| RegisterItemId::parse(&id).map_err(|_| RegisterError::Store))
            .transpose()
    }

    async fn import_row(
        &self,
        tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
        connector: &ConnectorName,
        provenance: &Provenance,
        row: &ImportRow,
        decls: &[ExtraFieldDecl],
    ) -> Result<Applied, RegisterError> {
        let existing = match self
            .linked(tx, connector, &row.scope, &row.external_id)
            .await?
        {
            Some(id) => store::load(tx, self.id, id)
                .await?
                .filter(|r| r.state != Stored::Removed),
            None => None,
        };
        let id = existing.as_ref().map_or_else(RegisterItemId::new, |r| r.id);
        let content = match &row.item {
            ImportItem::Element { fields } => {
                let element = rules::element(id, fields, decls, provenance.clone())?;
                Content::Element(element)
            }
            ImportItem::Relation {
                kind,
                from_external_id,
                to_external_id,
            } => {
                let from = self
                    .linked(tx, connector, &row.scope, from_external_id)
                    .await?
                    .ok_or(RegisterError::NotFound)?;
                let to = self
                    .linked(tx, connector, &row.scope, to_external_id)
                    .await?
                    .ok_or(RegisterError::NotFound)?;
                let mut fields = Map::new();
                fields.insert("kind".into(), json!(kind));
                fields.insert("from".into(), json!(from));
                fields.insert("to".into(), json!(to));
                let relation = rules::relation(id, &fields, provenance.clone())?;
                self.check_relation_ends(tx, &relation).await?;
                Content::Relation(relation)
            }
        };
        let applied = match &existing {
            None => {
                let state = store::transition(None, Event::LocalCreate)?;
                content
                    .write(self, tx, None, state, None, provenance)
                    .await?;
                Applied::Created
            }
            Some(previous) => {
                let state = store::transition(Some(previous.state), Event::ImportUpdate)?;
                if state == Stored::Draft(ordin_types::domain::register::DraftState::Conflicting) {
                    store::record_conflict(
                        tx,
                        self.id,
                        id,
                        &content.body()?,
                        None,
                        &provenance.stored(),
                    )
                    .await?;
                    store::set_state(tx, self.id, id, state, self.now()).await?;
                    Applied::Conflict(id)
                } else {
                    content
                        .write(
                            self,
                            tx,
                            Some(previous),
                            state,
                            previous.base_revision,
                            provenance,
                        )
                        .await?;
                    Applied::Updated
                }
            }
        };
        let now = self.now().to_wire();
        sqlx::query(
            "INSERT INTO register_links (register_id, item_id, connector, scope, external_id, external_revision, exchanged_at) VALUES (?,?,?,?,?,?,?) \
             ON CONFLICT(register_id, item_id, connector, scope) DO UPDATE SET external_id = excluded.external_id, \
             external_revision = excluded.external_revision, exchanged_at = excluded.exchanged_at",
        )
        .bind(self.id.to_string())
        .bind(id.to_string())
        .bind(&connector.0)
        .bind(&row.scope)
        .bind(&row.external_id)
        .bind(&row.external_revision)
        .bind(&now)
        .execute(&mut **tx)
        .await?;
        Ok(applied)
    }

    /// Internal Logic 14: the chosen local items with their links and the values last exchanged.
    pub async fn export_selection(
        &self,
        connector: ConnectorName,
        ids: Vec<RegisterItemId>,
    ) -> Result<Vec<ExportItem>, RegisterError> {
        let mut out = Vec::with_capacity(ids.len());
        for id in ids {
            let mut conn = self.inner.pool.acquire().await?;
            let row = store::load(&mut conn, self.id, id)
                .await?
                .filter(|r| r.state.live())
                .ok_or(RegisterError::NotFound)?;
            drop(conn);
            let links: Vec<ExternalLink> = self
                .links(id)
                .await?
                .into_iter()
                .filter(|l| l.connector == connector)
                .collect();
            let last_exchanged = match links.iter().map(|l| l.exchanged_at).max() {
                Some(at) => {
                    let body: Option<(String,)> = sqlx::query_as(
                        "SELECT body FROM register_versions WHERE register_id = ? AND item_id = ? AND recorded_at <= ? ORDER BY version DESC LIMIT 1",
                    )
                    .bind(self.id.to_string())
                    .bind(id.to_string())
                    .bind(at.to_wire())
                    .fetch_optional(&self.inner.pool)
                    .await?;
                    body.map(|(b,)| serde_json::from_str::<Value>(&b))
                        .transpose()?
                }
                None => None,
            };
            out.push(ExportItem {
                id,
                body: serde_json::from_str(&row.body)?,
                links,
                last_exchanged,
            });
        }
        Ok(out)
    }

    /// Internal Logic 14: sets the link's `external_id`, `external_revision` and `exchanged_at`.
    pub async fn record_exchange(
        &self,
        id: RegisterItemId,
        link: ExternalLink,
    ) -> Result<(), RegisterError> {
        let mut conn = self.inner.pool.acquire().await?;
        self.held_elsewhere(&mut conn, &[("id".to_owned(), id)])
            .await?;
        store::load(&mut conn, self.id, id)
            .await?
            .filter(|r| r.state != Stored::Removed)
            .ok_or(RegisterError::NotFound)?;
        sqlx::query(
            "INSERT INTO register_links (register_id, item_id, connector, scope, external_id, external_revision, exchanged_at) VALUES (?,?,?,?,?,?,?) \
             ON CONFLICT(register_id, item_id, connector, scope) DO UPDATE SET external_id = excluded.external_id, \
             external_revision = excluded.external_revision, exchanged_at = excluded.exchanged_at",
        )
        .bind(self.id.to_string())
        .bind(id.to_string())
        .bind(&link.connector.0)
        .bind(&link.scope)
        .bind(&link.external_id)
        .bind(&link.external_revision)
        .bind(link.exchanged_at.to_wire())
        .execute(&mut *conn)
        .await?;
        Ok(())
    }

    /// Internal Logic 14: records the proposal; nothing changes until the person confirms.
    pub async fn propose_deletion(
        &self,
        connector: ConnectorName,
        id: RegisterItemId,
        reason: String,
    ) -> Result<ProposedDeletionId, RegisterError> {
        let mut conn = self.inner.pool.acquire().await?;
        self.held_elsewhere(&mut conn, &[("id".to_owned(), id)])
            .await?;
        store::load(&mut conn, self.id, id)
            .await?
            .filter(|r| r.state.live())
            .ok_or(RegisterError::NotFound)?;
        let proposal = ProposedDeletionId::new();
        sqlx::query("INSERT INTO register_proposed_deletions (id, register_id, item_id, connector, reason, state, created_at) VALUES (?,?,?,?,?,'proposed',?)")
            .bind(proposal.to_string())
            .bind(self.id.to_string())
            .bind(id.to_string())
            .bind(&connector.0)
            .bind(&reason)
            .bind(self.now().to_wire())
            .execute(&mut *conn)
            .await?;
        drop(conn);
        self.event(
            "register_deletion_proposed",
            json!({ "id": proposal, "item_id": id, "connector": connector.0 }),
        )
        .await;
        Ok(proposal)
    }

    /// `register.confirm_deletion`: the person's answer to a proposed deletion.
    pub async fn confirm_deletion(
        &self,
        id: ProposedDeletionId,
        confirm: bool,
    ) -> Result<(), RegisterError> {
        let _writer = self.inner.write.lock().await;
        let mut tx = store::begin(&self.inner.pool).await?;
        let row: Option<(String, String)> =
            sqlx::query_as("SELECT item_id, state FROM register_proposed_deletions WHERE register_id = ? AND id = ?")
                .bind(self.id.to_string())
                .bind(id.to_string())
                .fetch_optional(&mut *tx)
                .await?;
        let (item, state) = row.ok_or(RegisterError::NotFound)?;
        if state != "proposed" {
            return Err(RegisterError::StateTransition);
        }
        if confirm {
            let item = RegisterItemId::parse(&item).map_err(|_| RegisterError::Store)?;
            self.delete_in(&mut tx, item).await?;
        }
        sqlx::query(
            "UPDATE register_proposed_deletions SET state = ? WHERE register_id = ? AND id = ?",
        )
        .bind(if confirm { "confirmed" } else { "declined" })
        .bind(self.id.to_string())
        .bind(id.to_string())
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        if confirm {
            self.withdraw_cards().await?;
        }
        Ok(())
    }
}

/// An item's content from outside the draft: imported or pulled.
#[derive(Clone)]
pub(crate) enum Content {
    Element(Element),
    Relation(Relation),
    Declaration(RegisterItemId, ExtraFieldDecl),
}

impl Content {
    pub(crate) fn id(&self) -> RegisterItemId {
        match self {
            Content::Element(e) => e.id,
            Content::Relation(r) => r.id,
            Content::Declaration(id, _) => *id,
        }
    }

    pub(crate) fn body(&self) -> Result<String, RegisterError> {
        Ok(match self {
            Content::Element(e) => serde_json::to_string(e)?,
            Content::Relation(r) => serde_json::to_string(r)?,
            Content::Declaration(_, d) => serde_json::to_string(d)?,
        })
    }

    pub(crate) async fn write(
        &self,
        service: &Register,
        tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
        previous: Option<&store::ItemRow>,
        state: Stored,
        base: Option<i64>,
        by: &Provenance,
    ) -> Result<(), RegisterError> {
        match self {
            Content::Element(e) => service
                .write_element(tx, previous, e, state, base, by)
                .await
                .map(drop),
            Content::Relation(r) => service
                .write_relation(tx, previous, r, state, base, by)
                .await
                .map(drop),
            Content::Declaration(id, _) => store::write(
                tx,
                previous,
                Write {
                    register: service.id,
                    id: previous.map_or(*id, |row| row.id),
                    item_kind: "field_decl",
                    columns: Columns::default(),
                    body: &self.body()?,
                    state,
                    base_revision: base,
                    provenance: &by.stored(),
                },
                service.now(),
            )
            .await
            .map(drop),
        }
    }
}
