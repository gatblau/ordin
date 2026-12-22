//! The agent builder's rows (ServiceApi.md SVC-AB-1, SVC-AB-2, SVC-AB-4) over the Authoring Service
//! (row 3.44) and the Ordin Host. Compiled only with the `authoring` switch; a build without it has
//! none of these rows, so none of these methods is reached.
//!
//! `authoring.waive`, `authoring.accept_proposal`, `authoring.add_to_my_agents` and
//! `ordin.return_to_ordin` are person-only
//! (`PERSON_ONLY_COMMANDS`): no tool, workflow step or block action names them.

#[cfg(feature = "authoring")]
mod built {
    use ordin_authoring::{
        AuthoringError, BuilderRunId as RunId, DescriptionId as Id, InterviewState,
    };
    use ordin_service_api::commands::builder as api;
    use ordin_service_api::commands::SavedCopy;
    use ordin_service_api::{Done, ServiceError};

    use crate::dashboard_export::stem_or;
    use crate::error::{DIALOG_CANCELLED, SAVE_COPY_FAILED};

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

        /// AB-MY-4: a refusal of **Add to my agents** says why in the person's words — "Ordin
        /// couldn't add it: <part>: <reason>" — with the reason the catalogue gave; any other
        /// error is the Authoring Service's as usual.
        // spec: ordin-desktop/components/AuthoringService#AB-MY-4
        fn add_refused(&self, error: AuthoringError) -> ServiceError {
            let AuthoringError::FieldsInvalidAt { at, reason } = &error else {
                return self.authoring_error(error);
            };
            let mut refused = self.refuse(error.code(), None);
            // AB-MY-4, AB-MY-5: a catalogue refusal says why; an older run names the newer one.
            let message = match at.as_str() {
                "agent" => Some((
                    ordin_localisation::id::DESKTOP_BUILDER_ADD_REFUSED,
                    "reason",
                )),
                "run" => Some((ordin_localisation::id::DESKTOP_BUILDER_ADD_NEWER_RUN, "run")),
                _ => None,
            };
            if let (Some((id, arg)), false) = (message, reason.trim().is_empty()) {
                if let Some(localisation) = &self.modules.localisation {
                    refused.message = localisation.message(
                        id,
                        &ordin_localisation::MessageArgs::new().with(
                            arg,
                            ordin_localisation::ArgValue::Text(reason.trim().to_owned()),
                        ),
                    );
                }
            }
            refused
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
                // spec: ordin-desktop/components/AuthoringService#AB-13b
                folder: std::path::Path::new(&view.folder)
                    .is_dir()
                    .then(|| view.folder.clone()),
                report: view.report,
            })
        }

        /// `authoring.save_description` (SVC-AB-7): the workspace's interview rendered as Markdown
        /// by the Authoring Service's own renderer (AB-12), then the save dialog with
        /// `<title> — interview.md` proposed and an atomic write, as `dashboards.export` does. An
        /// interview of another workspace is refused as not found; a cancelled dialog →
        /// `DSK_DIALOG_CANCELLED`; a write failure → `DSK_SAVE_COPY_FAILED`. The text is not logged.
        // spec: ordin-desktop/components/ServiceApi#SVC-AB-7
        pub(crate) async fn ab_save_description(
            &self,
            input: api::SaveDescriptionInput,
        ) -> Result<SavedCopy, ServiceError> {
            let interviews = self.authoring()?.interviews;
            let id = Id(input.description_id.0);
            let owner = interviews
                .workspace_of(id)
                .await
                .map_err(|e| self.authoring_error(e))?;
            if owner != input.workspace_id {
                return Err(self.authoring_error(AuthoringError::DescriptionNotFound));
            }
            let state = interviews
                .state(id)
                .await
                .map_err(|e| self.authoring_error(e))?;
            let markdown = ordin_authoring::render(&state);
            let shell = self.handle(&self.modules.shell)?;
            let path = shell
                .save_path(&interview_file_name(&state.title))
                .await
                .ok_or_else(|| self.own_refusal(DIALOG_CANCELLED, false))?;
            crate::shell::write_atomically(&path, markdown.as_bytes())
                .map_err(|_| self.own_refusal(SAVE_COPY_FAILED, true))?;
            Ok(SavedCopy {
                saved_path: path.to_string_lossy().into_owned(),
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

        /// **Add to my agents** (SVC-AB-8): the Authoring Service's `add_to_my_agents` for the
        /// workspace's run; its errors pass through as AB-MY-1 gives them.
        // spec: ordin-desktop/components/ServiceApi#SVC-AB-8
        pub(crate) async fn ab_add_to_my_agents(
            &self,
            input: api::AddToMyAgentsInput,
        ) -> Result<api::AddedAgent, ServiceError> {
            let added = self
                .authoring()?
                .runs
                .add_to_my_agents(RunId(input.run_id.0), input.workspace_id)
                .await
                .map_err(|e| self.add_refused(e))?;
            Ok(api::AddedAgent {
                agent: added.agent,
                instance: added.instance,
            })
        }

        /// **Show in folder** (SVC-AB-10): the Authoring Service's folder of the workspace's run
        /// (AB-SF-1), shown in the system's file manager as `files.show_in_folder` shows an item
        /// (DSK-SIF-1). A folder not yet on disk is refused, never created; the log line carries
        /// the run, never the path.
        // spec: ordin-desktop/components/ServiceApi#SVC-AB-10
        pub(crate) async fn ab_show_run_folder(
            &self,
            input: api::ShowRunFolderInput,
        ) -> Result<Done, ServiceError> {
            let folder = self
                .authoring()?
                .runs
                .run_folder(RunId(input.run_id.0), input.workspace_id)
                .await
                .map_err(|e| self.authoring_error(e))?;
            let revealer = self.handle(&self.modules.folder_revealer)?;
            revealer.reveal(&folder).map_err(|error| {
                // The system's error may quote the path: it is masked before the line is written.
                let error = error.replace(folder.to_string_lossy().as_ref(), "<item>");
                tracing::warn!(
                    component = "desktop",
                    run_id = input.run_id.0.to_string().as_str(),
                    error = error.as_str(),
                    "folder_reveal_failed"
                );
                self.own_refusal(crate::service_api::REVEAL_FAILED, true)
            })?;
            Ok(Done {})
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
    /// The name the save dialog proposes for an interview (SVC-AB-7): `<title> — interview.md`,
    /// the title cleaned as a dashboard's name is; "Interview" when nothing is left.
    // spec: ordin-desktop/components/ServiceApi#SVC-AB-7
    pub(crate) fn interview_file_name(title: &str) -> String {
        format!("{} — interview.md", stem_or(title, "Interview"))
    }
}
