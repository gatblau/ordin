//! Rows of `register_items` and `register_versions`, and the one draft-state transition function
//! (RegisterService.md *Internal Logic* 4).

use ordin_types::domain::register::{DraftState, ItemMeta, Provenance, SharedRevision};
use ordin_types::time::Timestamp;
use ordin_types::RegisterItemId;
use sqlx::{Sqlite, SqliteConnection, Transaction};

use sqlx::AssertSqlSafe;

use crate::error::RegisterError;

/// A row's stored state: a draft state, or `removed`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stored {
    Draft(DraftState),
    Removed,
}

impl Stored {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Stored::Draft(state) => state.as_str(),
            Stored::Removed => "removed",
        }
    }
    pub(crate) fn parse(raw: &str) -> Result<Stored, RegisterError> {
        Ok(match raw {
            "new" => Stored::Draft(DraftState::New),
            "clean" => Stored::Draft(DraftState::Clean),
            "edited" => Stored::Draft(DraftState::Edited),
            "deleted" => Stored::Draft(DraftState::Deleted),
            "conflicting" => Stored::Draft(DraftState::Conflicting),
            "removed" => Stored::Removed,
            _ => return Err(RegisterError::Store),
        })
    }
    /// True for a row the local tier shows as live: not deleted and not removed.
    pub(crate) fn live(self) -> bool {
        !matches!(self, Stored::Removed | Stored::Draft(DraftState::Deleted))
    }
}

/// The events of the transition table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)] // PublishAccepted and PullNewer are raised by publish and pull (Internal Logic 10, 11)
pub(crate) enum Event {
    LocalCreate,
    LocalEdit,
    LocalDelete,
    PublishAccepted,
    PullNewer,
    Resolve,
    ImportUpdate,
}

/// The table of *Internal Logic* 4. A pair not in it is `RGS_STATE_TRANSITION` and changes nothing.
// spec: ordin-desktop/components/RegisterService#RGS_STATE_TRANSITION
pub(crate) fn transition(from: Option<Stored>, event: Event) -> Result<Stored, RegisterError> {
    use DraftState::*;
    use Event::*;
    let to = match (from, event) {
        (None, LocalCreate) => Stored::Draft(New),
        (Some(Stored::Draft(New)), LocalEdit) => Stored::Draft(New),
        (Some(Stored::Draft(New)), LocalDelete) => Stored::Removed,
        (Some(Stored::Draft(Clean)), LocalEdit) => Stored::Draft(Edited),
        (Some(Stored::Draft(Clean)), LocalDelete) => Stored::Draft(Deleted),
        (Some(Stored::Draft(Edited)), LocalEdit) => Stored::Draft(Edited),
        (Some(Stored::Draft(Edited)), LocalDelete) => Stored::Draft(Deleted),
        (Some(Stored::Draft(New | Edited)), PublishAccepted) => Stored::Draft(Clean),
        (Some(Stored::Draft(Deleted)), PublishAccepted) => Stored::Removed,
        (Some(Stored::Draft(Clean)), PullNewer) => Stored::Draft(Clean),
        (Some(Stored::Draft(Edited | Deleted)), PullNewer) => Stored::Draft(Conflicting),
        (Some(Stored::Draft(Conflicting)), Resolve) => Stored::Draft(Edited),
        (Some(Stored::Draft(Clean)), ImportUpdate) => Stored::Draft(Clean),
        // SPEC-GAP-8: Internal Logic 13 updates a linked item "in state clean or new", but the table
        // of step 4 has no (new, connector import update) row. The import is applied and the item
        // stays new, as Internal Logic 13 says.
        (Some(Stored::Draft(New)), ImportUpdate) => Stored::Draft(New),
        (Some(Stored::Draft(Edited)), ImportUpdate) => Stored::Draft(Conflicting),
        _ => return Err(RegisterError::StateTransition),
    };
    Ok(to)
}

/// One row of `register_items`.
#[derive(Debug, Clone)]
pub(crate) struct ItemRow {
    pub id: RegisterItemId,
    pub item_kind: String,
    pub core_type: Option<String>,
    #[allow(dead_code)] // read by publish (Internal Logic 10)
    pub rel_kind: Option<String>,
    pub rel_from: Option<String>,
    pub rel_to: Option<String>,
    pub body: String,
    pub state: Stored,
    pub base_revision: Option<i64>,
    pub version: i64,
    pub provenance: String,
}

impl ItemRow {
    pub(crate) fn meta(&self) -> Option<ItemMeta> {
        match self.state {
            Stored::Draft(state) => Some(ItemMeta {
                state,
                base_revision: self.base_revision.map(SharedRevision),
                version: u32::try_from(self.version).unwrap_or(u32::MAX),
            }),
            Stored::Removed => None,
        }
    }
    pub(crate) fn provenance(&self) -> Provenance {
        Provenance::from_stored(&self.provenance).unwrap_or_default()
    }
}

pub(crate) const ITEM_COLUMNS: &str =
    "id, item_kind, core_type, rel_kind, rel_from, rel_to, body, state, base_revision, version, provenance";

type Row = (
    String,
    String,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    String,
    String,
    Option<i64>,
    i64,
    String,
);

pub(crate) fn from_row(row: Row) -> Result<ItemRow, RegisterError> {
    Ok(ItemRow {
        id: RegisterItemId::parse(&row.0).map_err(|_| RegisterError::Store)?,
        item_kind: row.1,
        core_type: row.2,
        rel_kind: row.3,
        rel_from: row.4,
        rel_to: row.5,
        body: row.6,
        state: Stored::parse(&row.7)?,
        base_revision: row.8,
        version: row.9,
        provenance: row.10,
    })
}

pub(crate) async fn load(
    conn: &mut SqliteConnection,
    id: RegisterItemId,
) -> Result<Option<ItemRow>, RegisterError> {
    let sql = format!("SELECT {ITEM_COLUMNS} FROM register_items WHERE id = ?");
    let row: Option<Row> = sqlx::query_as(AssertSqlSafe(sql))
        .bind(id.to_string())
        .fetch_optional(conn)
        .await?;
    row.map(from_row).transpose()
}

pub(crate) async fn load_many<'e, E>(
    exec: E,
    where_sql: &str,
    binds: &[String],
) -> Result<Vec<ItemRow>, RegisterError>
where
    E: sqlx::Executor<'e, Database = Sqlite>,
{
    let sql = format!("SELECT {ITEM_COLUMNS} FROM register_items WHERE {where_sql}");
    let mut query = sqlx::query_as::<_, Row>(AssertSqlSafe(sql));
    for bind in binds {
        query = query.bind(bind);
    }
    query
        .fetch_all(exec)
        .await?
        .into_iter()
        .map(from_row)
        .collect()
}

/// The planning-view columns copied from an element's body (DM-RG-1).
#[derive(Debug, Clone, Default)]
pub(crate) struct Columns {
    pub core_type: Option<String>,
    pub rel_kind: Option<String>,
    pub rel_from: Option<String>,
    pub rel_to: Option<String>,
    pub criticality: Option<String>,
    pub radar_ring: Option<String>,
    pub radar_quadrant: Option<String>,
    pub maturity_current: Option<i64>,
    pub maturity_target: Option<i64>,
    pub maturity_assessed_on: Option<String>,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
}

/// Everything one write puts in `register_items`.
pub(crate) struct Write<'a> {
    pub id: RegisterItemId,
    pub item_kind: &'static str,
    pub columns: Columns,
    pub body: &'a str,
    pub state: Stored,
    pub base_revision: Option<i64>,
    pub provenance: &'a str,
}

/// Inserts or replaces the item at its next version, and closes the previous version's interval at
/// `now` so the intervals stay contiguous (Internal Logic 9). Returns the new version.
pub(crate) async fn write(
    tx: &mut Transaction<'_, Sqlite>,
    previous: Option<&ItemRow>,
    item: Write<'_>,
    now: Timestamp,
) -> Result<i64, RegisterError> {
    let version = previous.map_or(1, |row| row.version + 1);
    let at = now.to_wire();
    let c = &item.columns;
    sqlx::query(
        "INSERT INTO register_items (id, item_kind, core_type, rel_kind, rel_from, rel_to, body, state, base_revision, \
         version, provenance, updated_at, criticality, radar_ring, radar_quadrant, maturity_current, maturity_target, \
         maturity_assessed_on, start_date, end_date) VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?) \
         ON CONFLICT(id) DO UPDATE SET core_type = excluded.core_type, rel_kind = excluded.rel_kind, \
         rel_from = excluded.rel_from, rel_to = excluded.rel_to, body = excluded.body, state = excluded.state, \
         base_revision = excluded.base_revision, version = excluded.version, provenance = excluded.provenance, \
         updated_at = excluded.updated_at, criticality = excluded.criticality, radar_ring = excluded.radar_ring, \
         radar_quadrant = excluded.radar_quadrant, maturity_current = excluded.maturity_current, \
         maturity_target = excluded.maturity_target, maturity_assessed_on = excluded.maturity_assessed_on, \
         start_date = excluded.start_date, end_date = excluded.end_date",
    )
    .bind(item.id.to_string())
    .bind(item.item_kind)
    .bind(&c.core_type)
    .bind(&c.rel_kind)
    .bind(&c.rel_from)
    .bind(&c.rel_to)
    .bind(item.body)
    .bind(item.state.as_str())
    .bind(item.base_revision)
    .bind(version)
    .bind(item.provenance)
    .bind(&at)
    .bind(&c.criticality)
    .bind(&c.radar_ring)
    .bind(&c.radar_quadrant)
    .bind(c.maturity_current)
    .bind(c.maturity_target)
    .bind(&c.maturity_assessed_on)
    .bind(&c.start_date)
    .bind(&c.end_date)
    .execute(&mut **tx)
    .await?;
    sqlx::query(
        "UPDATE register_versions SET recorded_to = ? WHERE item_id = ? AND recorded_to IS NULL",
    )
    .bind(&at)
    .bind(item.id.to_string())
    .execute(&mut **tx)
    .await?;
    sqlx::query("INSERT INTO register_versions (item_id, version, body, recorded_at, recorded_to) VALUES (?,?,?,?,NULL)")
        .bind(item.id.to_string())
        .bind(version)
        .bind(item.body)
        .bind(&at)
        .execute(&mut **tx)
        .await?;
    Ok(version)
}

/// Changes only the state of a row (no new version: the content is unchanged).
pub(crate) async fn set_state(
    tx: &mut Transaction<'_, Sqlite>,
    id: RegisterItemId,
    state: Stored,
    now: Timestamp,
) -> Result<(), RegisterError> {
    sqlx::query("UPDATE register_items SET state = ?, updated_at = ? WHERE id = ?")
        .bind(state.as_str())
        .bind(now.to_wire())
        .bind(id.to_string())
        .execute(&mut **tx)
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use DraftState::*;
    use Event::*;

    const STATES: [Option<Stored>; 7] = [
        None,
        Some(Stored::Draft(New)),
        Some(Stored::Draft(Clean)),
        Some(Stored::Draft(Edited)),
        Some(Stored::Draft(Deleted)),
        Some(Stored::Draft(Conflicting)),
        Some(Stored::Removed),
    ];
    const EVENTS: [Event; 7] = [
        LocalCreate,
        LocalEdit,
        LocalDelete,
        PublishAccepted,
        PullNewer,
        Resolve,
        ImportUpdate,
    ];

    /// The table of Internal Logic 4, with the SPEC-GAP-8 row; every other pair is refused.
    fn expected(from: Option<Stored>, event: Event) -> Option<Stored> {
        let d = |s| Some(Stored::Draft(s));
        Some(match (from, event) {
            (None, LocalCreate) => Stored::Draft(New),
            (f, LocalEdit) if f == d(New) => Stored::Draft(New),
            (f, LocalDelete) if f == d(New) => Stored::Removed,
            (f, LocalEdit) if f == d(Clean) || f == d(Edited) => Stored::Draft(Edited),
            (f, LocalDelete) if f == d(Clean) || f == d(Edited) => Stored::Draft(Deleted),
            (f, PublishAccepted) if f == d(New) || f == d(Edited) => Stored::Draft(Clean),
            (f, PublishAccepted) if f == d(Deleted) => Stored::Removed,
            (f, PullNewer) if f == d(Clean) => Stored::Draft(Clean),
            (f, PullNewer) if f == d(Edited) || f == d(Deleted) => Stored::Draft(Conflicting),
            (f, Resolve) if f == d(Conflicting) => Stored::Draft(Edited),
            (f, ImportUpdate) if f == d(Clean) => Stored::Draft(Clean),
            (f, ImportUpdate) if f == d(New) => Stored::Draft(New),
            (f, ImportUpdate) if f == d(Edited) => Stored::Draft(Conflicting),
            _ => return None,
        })
    }

    // spec: ordin-desktop/components/RegisterService#RGS_STATE_TRANSITION
    #[test]
    fn the_draft_state_table_and_nothing_else() {
        let mut allowed = 0;
        for from in STATES {
            for event in EVENTS {
                match (transition(from, event), expected(from, event)) {
                    (Ok(to), Some(want)) => {
                        assert_eq!(to, want, "{from:?} {event:?}");
                        allowed += 1;
                    }
                    (Err(e), None) => assert_eq!(e.code(), "RGS_STATE_TRANSITION"),
                    (got, want) => panic!("{from:?} {event:?}: {got:?} vs {want:?}"),
                }
            }
        }
        assert_eq!(allowed, 17);
    }
}
