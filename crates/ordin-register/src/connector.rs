//! The connector boundary (RegisterService.md *Internal Logic* 14; the import is in `connector_import`): in-process only, with no
//! Service API command and no tool. Imported text is stored as data and is never placed in an
//! instruction to a model.

use ordin_types::domain::register::{
    ConnectorName, Element, ExternalLink, ExtraFieldDecl, Provenance, Relation,
};
use ordin_types::{ProposedDeletionId, RegisterItemId};
use serde_json::{json, Value};

use crate::error::RegisterError;
use crate::model::ExportItem;
use crate::registers::Register;
use crate::store::{self, Columns, Stored, Write};

impl Register {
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
