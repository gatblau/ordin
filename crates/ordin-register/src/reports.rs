//! The ten reports on the register's items (RegisterService.md *Internal Logic* 15). The figures are
//! computed by `ordin_types::domain::register::reports`, which the shared tier uses too.

use chrono::{DateTime, Utc};
use ordin_types::domain::register::reports::{RecordedVersion, ReportInputs, ReportPlan};
use ordin_types::domain::register::{CoreType, Tier};
use ordin_types::time::Timestamp;

use crate::error::RegisterError;
use crate::model::{RegisterRead, RegisterReadOf, ReportAnswer, ReportRequest};
use crate::service::RegisterService;
use crate::store;

impl RegisterService {
    /// Internal Logic 15.
    pub async fn report(&self, req: ReportRequest) -> Result<ReportAnswer, RegisterError> {
        let plan = ReportPlan::parse(&req, self.today())?;
        if req.tier == Tier::Shared {
            return match self.read_shared(RegisterRead::Report(req)).await?.answer {
                RegisterReadOf::Report(answer) => Ok(answer),
                _ => Err(RegisterError::Store),
            };
        }
        let mut inputs = ReportInputs {
            tier: Tier::Local,
            today: self.today(),
            elements: Vec::new(),
            relations: Vec::new(),
            declarations: self.declarations().await?,
            versions: Vec::new(),
            differences: Vec::new(),
        };
        let rows = store::load_many(
            &self.inner.pool,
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
        if let Some(core_type) = plan.versions_of() {
            inputs.versions = self.recorded_versions(core_type).await?;
        }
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

    /// Every version of the live elements of `core_type`, oldest first.
    async fn recorded_versions(
        &self,
        core_type: CoreType,
    ) -> Result<Vec<RecordedVersion>, RegisterError> {
        let rows: Vec<(String, String, Option<String>)> = sqlx::query_as(
            "SELECT v.body, v.recorded_at, v.recorded_to FROM register_versions v JOIN register_items i ON i.id = v.item_id \
             WHERE i.item_kind = 'element' AND i.core_type = ? AND i.state NOT IN ('deleted','removed') \
             ORDER BY v.recorded_at, v.version",
        )
        .bind(core_type.as_str())
        .fetch_all(&self.inner.pool)
        .await?;
        let time = |raw: String| -> Result<DateTime<Utc>, RegisterError> {
            Ok(serde_json::from_value::<Timestamp>(serde_json::Value::String(raw))?.0)
        };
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
}
