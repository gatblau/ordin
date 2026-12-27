//! Copying elements and patterns from another register into the one a workspace uses (RegisterService.md
//! RGS-NR-5 and RGS-OR-4). A copy has ids of its own and no tie to what it was copied from.

use std::collections::HashMap;

use ordin_types::domain::register::planning::{PlanningKind, PlanningRecord};
use ordin_types::domain::register::rules::{self, declaration_id};
use ordin_types::domain::register::{
    Element, ElementStatus, ExtraFieldDecl, FieldKey, Provenance, RegisterAt,
};
use ordin_types::{RegisterId, RegisterItemId, WorkspaceId};
use serde_json::{json, Value};
use sqlx::{Sqlite, Transaction};

use crate::connector::Content;
use crate::error::RegisterError;
use crate::model::{Copied, CopyWhat, LeftOut, LeftOutWhat};
use crate::planning;
use crate::registers::{Need, Register};
use crate::service::RegisterService;
use crate::store::{self, Event, Stored};

/// The most items of one request.
const COPY_MAX: usize = 100;

/// One item copied.
struct One {
    id: RegisterItemId,
    /// The items written for it, itself included.
    items: u32,
    left_out: Vec<LeftOut>,
}

impl RegisterService {
    /// Copies items of `from`, any other register, into the workspace's own: all of them or none.
    // spec: ordin-desktop/components/RegisterService#RGS-OR-4
    pub async fn copy(
        &self,
        workspace_id: WorkspaceId,
        from: RegisterId,
        what: Vec<CopyWhat>,
    ) -> Result<Copied, RegisterError> {
        if !(1..=COPY_MAX).contains(&what.len()) {
            return Err(RegisterError::CoreFieldValue { at: "/what".into() });
        }
        // The workspace's choice cannot change while this lock is held.
        let writer = self.inner.write.lock().await;
        let main = self
            .at(RegisterAt::Main { workspace_id }, Need::Change)
            .await?;
        if from == main.id {
            return Err(RegisterError::RegisterUnknown);
        }
        let from = RegisterAt::Named { register: from };
        let source = self.at(from, Need::Read).await?;
        let (theirs, mut ours) = (source.declarations().await?, main.declarations().await?);
        let mut tx = store::begin(&self.inner.pool).await?;
        let mut copied = Copied {
            ids: Vec::with_capacity(what.len()),
            items: 0,
            left_out: Vec::new(),
        };
        // An entry that is repeated is copied once.
        let mut made: HashMap<CopyWhat, RegisterItemId> = HashMap::new();
        for entry in what {
            let id = match made.get(&entry) {
                Some(id) => *id,
                None => {
                    let one = match entry {
                        CopyWhat::Element(id) => {
                            main.copy_element(&mut tx, &source, id, &theirs, &mut ours)
                                .await?
                        }
                        CopyWhat::Pattern(id) => main.copy_pattern(&mut tx, &source, id).await?,
                    };
                    copied.items += one.items;
                    copied.left_out.extend(one.left_out);
                    made.insert(entry, one.id);
                    one.id
                }
            };
            copied.ids.push(id);
        }
        tx.commit().await?;
        drop(writer);
        main.withdraw_cards().await?;
        main.refresh_decls().await?;
        tracing::info!(
            register.action = "copy",
            register.tier = "local",
            register.items = copied.items,
            "register.written"
        );
        let data = json!({ "items": copied.items, "left_out": copied.left_out.len() });
        main.event("register_copied", data).await;
        Ok(copied)
    }
}

impl Register {
    async fn copy_element(
        &self,
        tx: &mut Transaction<'_, Sqlite>,
        source: &Register,
        id: RegisterItemId,
        theirs: &[ExtraFieldDecl],
        ours: &mut Vec<ExtraFieldDecl>,
    ) -> Result<One, RegisterError> {
        let row = store::load(tx, source.id, id)
            .await?
            .filter(|row| row.state.live() && row.item_kind == "element")
            .ok_or(RegisterError::NotFound)?;
        let mut element: Element = serde_json::from_str(&row.body)?;
        let mut left_out = Vec::new();
        let mut leave = |what| {
            left_out.push(LeftOut {
                on: element.name.clone(),
                what,
            });
        };
        if let Some(parent) = element.parent {
            let names = planning::names_of(tx, source.id, &[parent]).await?;
            let name = names.get(&parent).map(|(name, ..)| name.clone());
            leave(LeftOutWhat::Parent {
                name: name.unwrap_or_default(),
            });
        }
        let mut items = 1;
        let mut extra = std::mem::take(&mut element.extra);
        let mut misfits = Vec::new();
        for (key, value) in &extra {
            let same = |d: &&ExtraFieldDecl| is_for(d, &element, key);
            let decl = theirs.iter().find(same);
            let fits = match (ours.iter().find(same), decl) {
                (Some(held), _) => rules::fits(held, value),
                (None, Some(decl)) if rules::fits(decl, value) => {
                    let declared = self.copy_declaration(tx, decl).await?;
                    if declared {
                        items += 1;
                        ours.push(decl.clone());
                    }
                    declared
                }
                (None, _) => false,
            };
            if !fits {
                let label = decl.map_or_else(|| key.0.clone(), |d| d.label.clone());
                misfits.push((key.clone(), label));
            }
        }
        for (key, label) in misfits {
            extra.remove(&key);
            leave(LeftOutWhat::Field { label });
        }
        element.extra = extra;
        element.parent = None;
        element.external_links = Vec::new();
        let Value::Object(fields) = serde_json::to_value(&element)? else {
            return Err(RegisterError::Store);
        };
        let by = Provenance::Local;
        let copy = rules::element(RegisterItemId::new(), &fields, ours, by.clone())?;
        let state = store::transition(None, Event::LocalCreate)?;
        self.write_element(tx, None, &copy, state, None, &by)
            .await?;
        Ok(One {
            id: copy.id,
            items,
            left_out,
        })
    }

    /// Declares a field as another register declares it. `false` when elements here hold values of that key
    /// that would not fit it.
    async fn copy_declaration(
        &self,
        tx: &mut Transaction<'_, Sqlite>,
        decl: &ExtraFieldDecl,
    ) -> Result<bool, RegisterError> {
        if self.misfits(tx, decl).await? {
            return Ok(false);
        }
        // A field that was removed here is declared again, as an import does.
        let row = self.declaration_row(tx, decl).await?;
        let state = store::transition(row.as_ref().map(|r| r.state), Event::ImportAdd)?;
        let base = row
            .as_ref()
            .filter(|r| r.state != Stored::Removed)
            .and_then(|r| r.base_revision);
        let id = declaration_id(decl.core_type.as_str(), &decl.key.0);
        Content::Declaration(id, decl.clone())
            .write(self, tx, row.as_ref(), state, base, &Provenance::Local)
            .await?;
        Ok(true)
    }

    async fn copy_pattern(
        &self,
        tx: &mut Transaction<'_, Sqlite>,
        source: &Register,
        id: RegisterItemId,
    ) -> Result<One, RegisterError> {
        let row = planning::load(tx, source.id, id)
            .await?
            .filter(|row| row.state.live());
        let Some(PlanningRecord::Pattern(mut pattern)) = row.map(|row| row.record) else {
            return Err(RegisterError::NotFound);
        };
        pattern.id = RegisterItemId::new();
        pattern.status = ElementStatus::Active;
        let copy = pattern.id;
        self.add_planning(tx, PlanningRecord::Pattern(pattern))
            .await?;
        let mut items = 1;
        let mut left_out = Vec::new();
        // The roles first: the connections name them.
        let mut roles: HashMap<RegisterItemId, RegisterItemId> = HashMap::new();
        for kind in [PlanningKind::PatternRole, PlanningKind::PatternLink] {
            let part = format!("{} AND parent_id = ? AND record_kind = ?", planning::LIVE);
            let wanted = [id.to_string(), kind.as_str().to_owned()];
            for row in planning::load_many(tx, source.id, &part, &wanted).await? {
                let record = match row.record {
                    PlanningRecord::PatternRole(mut role) => {
                        let mut named = std::mem::take(&mut role.approved);
                        named.extend(role.family);
                        let names = planning::names_of(tx, source.id, &named).await?;
                        for item in named {
                            let name = names.get(&item).map(|(name, ..)| name.clone());
                            let name = name.unwrap_or_default();
                            let what = if role.family == Some(item) {
                                LeftOutWhat::Family { name }
                            } else {
                                LeftOutWhat::Approved { name }
                            };
                            left_out.push(LeftOut {
                                on: role.name.clone(),
                                what,
                            });
                        }
                        role.family = None;
                        role.pattern = copy;
                        let own = RegisterItemId::new();
                        roles.insert(role.id, own);
                        role.id = own;
                        PlanningRecord::PatternRole(role)
                    }
                    PlanningRecord::PatternLink(mut link) => {
                        let end = |role: Option<RegisterItemId>| {
                            role.map(|role| roles.get(&role).copied().ok_or(RegisterError::Store))
                                .transpose()
                        };
                        (link.from, link.to) = (end(link.from)?, end(link.to)?);
                        link.pattern = copy;
                        link.id = RegisterItemId::new();
                        PlanningRecord::PatternLink(link)
                    }
                    _ => continue,
                };
                self.add_planning(tx, record).await?;
                items += 1;
            }
        }
        Ok(One {
            id: copy,
            items,
            left_out,
        })
    }
}

/// Whether `decl` declares the field `key` of `element`'s type.
fn is_for(decl: &ExtraFieldDecl, element: &Element, key: &FieldKey) -> bool {
    decl.core_type == element.core_type && decl.key == *key
}
