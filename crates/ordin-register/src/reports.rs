//! The reports on the register's items (RegisterService.md *Internal Logic* 15). The figures are
//! computed by `ordin_types::domain::register::reports`, which the shared tier uses too.

use std::collections::{HashMap, HashSet};

use chrono::{DateTime, Utc};
use ordin_types::domain::register::reports::{
    Assessments, RecordedRelation, RecordedVersion, ReportInputs, ReportPlan,
};
use ordin_types::domain::register::{CoreType, Tier};
use ordin_types::time::Timestamp;
use ordin_types::RegisterItemId;

use crate::error::RegisterError;
use crate::model::{RegisterRead, RegisterReadOf, ReportAnswer, ReportRequest};
use crate::planning;
use crate::registers::Register;
use crate::store;

impl Register {
    /// Internal Logic 15.
    pub async fn report(&self, req: ReportRequest) -> Result<ReportAnswer, RegisterError> {
        let plan = ReportPlan::parse(&req, self.today())?;
        if req.tier == Tier::Shared {
            return match self.read_shared(RegisterRead::Report(req)).await?.answer {
                RegisterReadOf::Report(answer) => Ok(answer),
                _ => Err(RegisterError::Store),
            };
        }
        let inputs = self.report_inputs(&plan).await?;
        let (figures, truncated) = plan.run(&inputs)?;
        tracing::info!(
            register.action = "report",
            register.tier = "local",
            "register.read"
        );
        Ok(ReportAnswer {
            tier: Tier::Local,
            revision: None,
            figures,
            truncated,
        })
    }

    /// What the report reads of this tier.
    pub(crate) async fn report_inputs(
        &self,
        plan: &ReportPlan,
    ) -> Result<ReportInputs, RegisterError> {
        let mut inputs = ReportInputs {
            tier: Tier::Local,
            today: self.today(),
            elements: Vec::new(),
            relations: Vec::new(),
            declarations: self.declarations().await?,
            versions: Vec::new(),
            relation_versions: Vec::new(),
            differences: Vec::new(),
            planning: Vec::new(),
            unpublished: HashSet::new(),
            changed_at: HashMap::new(),
        };
        let rows = store::load_many(
            &self.inner.pool,
            self.id,
            "item_kind IN ('element','relation') AND state NOT IN ('deleted','removed') ORDER BY id",
            &[],
        )
        .await?;
        for row in rows {
            if row.item_kind == "element" {
                inputs.elements.push(serde_json::from_str(&row.body)?);
            } else {
                inputs.relations.push(serde_json::from_str(&row.body)?);
            }
        }
        for core_type in plan.versions_of() {
            let versions = self.recorded_versions(*core_type).await?;
            inputs.versions.extend(versions);
        }
        if let Some(kind) = plan.relation_versions_of() {
            inputs.relation_versions = self.recorded_relations(kind).await?;
        }
        if plan.reads_planning() {
            let mut conn = self.inner.pool.acquire().await?;
            let others = "record_kind NOT IN ('principle_assessment','principle_exception')";
            let (which, binds) = match plan.assessments() {
                Assessments::All => (planning::LIVE.to_owned(), Vec::new()),
                Assessments::None => (format!("{} AND {others}", planning::LIVE), Vec::new()),
                Assessments::Of(id) => (
                    format!("{} AND ({others} OR subject_id = ?)", planning::LIVE),
                    vec![id.to_string()],
                ),
            };
            let records = planning::load_many(&mut conn, self.id, &which, &binds).await?;
            // The mark in the record does not say so: an edit here makes a published record local again.
            let unpublished = records.iter().filter(|row| row.base_revision.is_none());
            inputs.unpublished = unpublished.map(|row| row.record.id()).collect();
            inputs.planning = records.into_iter().map(|row| row.record).collect();
        }
        if plan.reads_changed_at() {
            inputs.changed_at = self.changed_at().await?;
        }
        Ok(inputs)
    }

    /// When the newest version of each element was written.
    async fn changed_at(&self) -> Result<HashMap<RegisterItemId, DateTime<Utc>>, RegisterError> {
        let rows: Vec<(String, String)> = sqlx::query_as(
            "SELECT v.item_id, v.recorded_at FROM register_versions v JOIN register_items i ON i.register_id = v.register_id AND i.id = v.item_id \
             WHERE i.register_id = ? AND i.item_kind = 'element' AND v.recorded_to IS NULL",
        )
        .bind(self.id.to_string())
        .fetch_all(&self.inner.pool)
        .await?;
        rows.into_iter()
            .map(|(id, at)| {
                Ok((
                    serde_json::from_value(serde_json::Value::String(id))?,
                    time(at)?,
                ))
            })
            .collect()
    }

    /// Every version of the live elements of `core_type`, oldest first.
    async fn recorded_versions(
        &self,
        core_type: CoreType,
    ) -> Result<Vec<RecordedVersion>, RegisterError> {
        let rows: Vec<(String, String, Option<String>)> = sqlx::query_as(
            "SELECT v.body, v.recorded_at, v.recorded_to FROM register_versions v JOIN register_items i ON i.register_id = v.register_id AND i.id = v.item_id \
             WHERE i.register_id = ? AND i.item_kind = 'element' AND i.core_type = ? AND i.state NOT IN ('deleted','removed') \
             ORDER BY v.recorded_at, v.version",
        )
        .bind(self.id.to_string())
        .bind(core_type.as_str())
        .fetch_all(&self.inner.pool)
        .await?;
        rows.into_iter()
            .map(|(body, at, to)| {
                Ok(RecordedVersion {
                    element: serde_json::from_str(&body)?,
                    recorded_at: time(at)?,
                    recorded_to: to.map(time).transpose()?,
                })
            })
            .collect()
    }

    /// Every version of the live relations of `kind`, oldest first.
    async fn recorded_relations(&self, kind: &str) -> Result<Vec<RecordedRelation>, RegisterError> {
        let rows: Vec<(String, String, Option<String>)> = sqlx::query_as(
            "SELECT v.body, v.recorded_at, v.recorded_to FROM register_versions v JOIN register_items i ON i.register_id = v.register_id AND i.id = v.item_id \
             WHERE i.register_id = ? AND i.item_kind = 'relation' AND i.rel_kind = ? AND i.state NOT IN ('deleted','removed') \
             ORDER BY v.recorded_at, v.version",
        )
        .bind(self.id.to_string())
        .bind(kind)
        .fetch_all(&self.inner.pool)
        .await?;
        rows.into_iter()
            .map(|(body, at, to)| {
                Ok(RecordedRelation {
                    relation: serde_json::from_str(&body)?,
                    recorded_at: time(at)?,
                    recorded_to: to.map(time).transpose()?,
                })
            })
            .collect()
    }
}

fn time(raw: String) -> Result<DateTime<Utc>, RegisterError> {
    Ok(serde_json::from_value::<Timestamp>(serde_json::Value::String(raw))?.0)
}
