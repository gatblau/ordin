//! The agent builder's rows (ServiceApi.md SVC-AB-1, SVC-AB-2, SVC-AB-4) over the Authoring Service
//! (row 3.44) and the Ordin Host. Compiled only with the `authoring` switch; a build without it has
//! none of these rows, so none of these methods is reached.
//!
//! `authoring.waive`, `authoring.accept_proposal` and `ordin.return_to_ordin` are person-only
//! (`PERSON_ONLY_COMMANDS`): no tool, workflow step or block action names them.

#[cfg(feature = "authoring")]
mod built {
    use ordin_authoring::{
        AuthoringError, BuilderRunId as RunId, DescriptionId as Id, InterviewState,
    };
    use ordin_service_api::commands::builder as api;
    use ordin_service_api::{Done, ServiceError};

    use crate::hosts_authoring::AuthoringModules;
    use crate::service_api::DesktopServiceApi;

    impl DesktopServiceApi {
        fn authoring(&self) -> Result<AuthoringModules, ServiceError> {
            self.handle(&self.modules.authoring)
        }

        /// The Authoring Service's error with its registry code and sentence.
        fn authoring_error(&self, error: AuthoringError) -> ServiceError {
            self.refuse(error.code(), None)
        }

        // spec: ordin-desktop/components/ServiceApi#SVC-AB-1
        pub(crate) async fn ab_descriptions(
            &self,
            input: api::AuthoringWorkspace,
        ) -> Result<Vec<api::DescriptionSummary>, ServiceError> {
            let out = self
                .authoring()?
                .interviews
                .descriptions(input.0)
                .await
                .map_err(|e| self.authoring_error(e))?;
            self.restate(out)
        }

        /// SVC-AB-4: every section's key, state and items.
        // spec: ordin-desktop/components/ServiceApi#SVC-AB-4
        pub(crate) async fn ab_description(
            &self,
            input: api::DescriptionId,
        ) -> Result<api::DescriptionView, ServiceError> {
            let state = self
                .authoring()?
                .interviews
                .state(Id(input.0))
                .await
                .map_err(|e| self.authoring_error(e))?;
            self.description_view(state)
        }

        fn description_view(
            &self,
            state: InterviewState,
        ) -> Result<api::DescriptionView, ServiceError> {
            let sections = state
                .sections
                .iter()
                .map(|s| {
                    Ok(api::DescriptionSectionView {
                        key: s.key.as_str().to_owned(),
                        state: self.restate(s.state)?,
                        items: s
                            .items
                            .iter()
                            .map(|i| api::DescriptionItemView {
                                evidence: i.evidence.0.clone(),
                                text: i.text.clone(),
                                superseded_by: i.superseded_by.as_ref().map(|r| r.0.clone()),
                            })
                            .collect(),
                    })
                })
                .collect::<Result<Vec<_>, ServiceError>>()?;
            Ok(api::DescriptionView {
                id: api::DescriptionId(state.description.0),
                kind: self.restate(state.kind)?,
                title: state.title,
                status: self.restate(state.status)?,
                stop_reason: self.restate(state.stop_reason)?,
                sections,
            })
        }

        // spec: ordin-desktop/components/ServiceApi#SVC-AB-1
        pub(crate) async fn ab_builder_runs(
            &self,
            input: api::AuthoringWorkspace,
        ) -> Result<Vec<api::BuilderRunSummary>, ServiceError> {
            let out = self
                .authoring()?
                .runs
                .runs(input.0)
                .await
                .map_err(|e| self.authoring_error(e))?;
            self.restate(out)
        }

        // spec: ordin-desktop/components/ServiceApi#SVC-AB-1
        pub(crate) async fn ab_builder_run(
            &self,
            input: api::BuilderRunId,
        ) -> Result<api::BuilderRunView, ServiceError> {
            let view = self
                .authoring()?
                .runs
                .view(RunId(input.0))
                .await
                .map_err(|e| self.authoring_error(e))?;
            self.run_view(view)
        }

        /// SVC-AB-4: the latest round's verdicts, the open failures, the waivers, the proposal and
        /// the report.
        // spec: ordin-desktop/components/ServiceApi#SVC-AB-4
        fn run_view(
            &self,
            view: ordin_authoring::BuilderRunView,
        ) -> Result<api::BuilderRunView, ServiceError> {
            let latest: Vec<_> = view
                .verdicts
                .iter()
                .filter(|v| v.round == view.round)
                .map(|v| v.verdict.clone())
                .collect();
            Ok(api::BuilderRunView {
                id: api::BuilderRunId(view.id.0),
                operation: self.restate(view.operation)?,
                status: self.restate(view.status)?,
                stop_reason: self.restate(view.stop_reason)?,
                round: view.round,
                round_cap: view.round_cap,
                verdicts: self.restate(latest)?,
                open_failures: self.restate(view.open_failures)?,
                waivers: self.restate(view.waivers)?,
                proposals: self.restate(view.proposals)?,
                report: view.report,
            })
        }

        /// AB-18: only the person waives.
        // spec: ordin-desktop/components/ServiceApi#SVC-AB-1
        pub(crate) async fn ab_waive(
            &self,
            input: api::WaiveInput,
        ) -> Result<api::BuilderRunView, ServiceError> {
            let view = self
                .authoring()?
                .runs
                .waive(RunId(input.run.0), &input.part, &input.criterion)
                .await
                .map_err(|e| self.authoring_error(e))?;
            self.run_view(view)
        }

        /// AB-20: only the entries the person ticked are applied.
        // spec: ordin-desktop/components/ServiceApi#SVC-AB-1
        pub(crate) async fn ab_accept_proposal(
            &self,
            input: api::AcceptProposalInput,
        ) -> Result<api::BuilderRunView, ServiceError> {
            let view = self
                .authoring()?
                .runs
                .accept_proposal(RunId(input.run.0), &input.entries)
                .await
                .map_err(|e| self.authoring_error(e))?;
            self.run_view(view)
        }

        /// **Back to Ordin**: `OH_CONVERSATION_NOT_HELD` passes through, permanent (SVC-AB-2).
        // spec: ordin-desktop/components/ServiceApi#SVC-AB-2
        pub(crate) async fn ab_return_to_ordin(
            &self,
            input: api::OrdinReturnToOrdinInput,
        ) -> Result<Done, ServiceError> {
            let host = self.handle(&self.modules.ordin_host)?;
            host.return_to_ordin(input.workspace_id)
                .await
                .map_err(|e| self.module_error(e))?;
            Ok(Done {})
        }

        /// The agent holding the workspace's conversation, read when a conversation tab is drawn so
        /// the held bar shows after a reload (SVC-AB-5).
        // spec: ordin-desktop/components/ServiceApi#SVC-AB-5
        pub(crate) fn ab_held_conversation(
            &self,
            input: api::OrdinHeldConversationInput,
        ) -> Result<api::HeldConversationView, ServiceError> {
            let host = self.handle(&self.modules.ordin_host)?;
            Ok(api::HeldConversationView {
                agent_name: host
                    .held_conversation(input.workspace_id)
                    .map(|held| held.agent_name),
            })
        }
    }
}
