//! Sub-agents come and go with their parent (PackageCatalogue.md amendment 2026-12-15, PKG-SA-1 to
//! PKG-SA-6): reading an agent's `subAgents` and `usage`, resolving the sub-agents below it in its
//! own repository, and the shared steps of add, remove and update.

use ordin_checker::{InstallCheck, InstallVerdict};
use ordin_resolver::model::{
    slug_from_id, AgentUsage, Resolution, ResolutionPlan, SourceScope, SourcedPart,
    WorkspaceProfileSpec,
};
use ordin_resolver::ResolveRequest;
use std::path::Path;

use ordin_installers::InstallRequest;
use ordin_types::domain::agents::AgentInstanceStatus;
use ordin_types::{AgentInstanceId, AgentRepositoryId, WorkspaceId};

use crate::add::{apply_inspected, part_names, NewInstance};
use crate::catalogue::PackageCatalogue;
use crate::error::PackageError;
use crate::request::{map_resolve_error, resolve_request, Failure, PlanInputs};
use crate::store::{self, InstanceRow};
use crate::types::{AddOutcome, InstalledAgent, PreviewSubAgent};

/// The most levels below an agent its sub-agents may go (PKG-SA-2).
const MAX_DEPTH: usize = 3;

/// One sub-agent below the agent being added or updated, parents before children.
#[derive(Debug, Clone)]
pub(crate) struct SubAgentPlan {
    /// The index in the same list of the sub-agent that names this one; None for the root agent.
    pub parent: Option<usize>,
    /// Its `as` in the naming agent's file.
    pub name: String,
    pub sourced: SourcedPart,
}

/// A sub-agent's resolved and checked plan, ready to install.
pub(crate) struct CheckedSubAgent {
    pub plan: SubAgentPlan,
    pub id: AgentInstanceId,
    pub request: ResolveRequest,
    pub resolved: ResolutionPlan,
    pub check_run_id: String,
}

/// What checking every sub-agent found when one of them cannot be added.
pub(crate) enum SubAgentRefusal {
    Outcome(Box<AddOutcome>),
    Error(PackageError),
}

impl From<PackageError> for SubAgentRefusal {
    fn from(error: PackageError) -> Self {
        SubAgentRefusal::Error(error)
    }
}

impl PackageCatalogue {
    /// The agent's file through the Catalogue Service, read for `subAgents` and `usage`; None
    /// when the source does not hold it.
    pub(crate) async fn profile_of(
        &self,
        scope: &SourceScope,
        identifier: &str,
        version: Option<&str>,
    ) -> Result<Option<(SourcedPart, WorkspaceProfileSpec)>, PackageError> {
        let resolution = self
            .inner
            .ports
            .catalogue
            .resolve_profile(scope, identifier, version)
            .await
            .map_err(|_| {
                PackageError::library_unavailable(false, "the agent's file is unreadable")
            })?;
        match resolution {
            Resolution::Found(sourced) => {
                // AM-SA-3: a profile whose keys do not read is not loaded, so it is not here.
                let spec = sourced.manifest.workspace_profile().unwrap_or_default();
                Ok(Some((sourced, spec)))
            }
            Resolution::NotFound | Resolution::Ambiguous { .. } => Ok(None),
        }
    }

    /// PKG-SA-1: an agent marked `sub-agent-only` is never added on its own.
    // spec: ordin-desktop/components/PackageCatalogue#PKG-SA-1
    pub(crate) fn refuse_sub_agent_only(spec: &WorkspaceProfileSpec) -> Result<(), PackageError> {
        if spec.usage == AgentUsage::SubAgentOnly {
            return Err(PackageError::agent_not_offered(
                "This agent comes only with another agent.",
            ));
        }
        Ok(())
    }

    /// PKG-SA-2: every sub-agent below `root`, resolved in the root's own repository at the commit
    /// the catalogue follows, parents before children. A sub-agent not found there, a loop, or a
    /// depth over three is `PKG_SUB_AGENT_UNAVAILABLE`.
    // spec: ordin-desktop/components/PackageCatalogue#PKG-SA-2
    pub(crate) async fn resolve_sub_agents(
        &self,
        scope: &SourceScope,
        repository: AgentRepositoryId,
        root_identifier: &str,
        root: &WorkspaceProfileSpec,
    ) -> Result<Vec<SubAgentPlan>, PackageError> {
        let mut out: Vec<SubAgentPlan> = Vec::new();
        // (index of the naming sub-agent, its identifiers from the root down, its sub-agents)
        let mut pending: Vec<(Option<usize>, Vec<String>, WorkspaceProfileSpec)> =
            vec![(None, vec![root_identifier.to_owned()], root.clone())];
        while let Some((parent, path, spec)) = pending.pop() {
            for sub in &spec.sub_agents {
                if path.len() > MAX_DEPTH || path.contains(&sub.id) {
                    return Err(PackageError::sub_agent_unavailable(&sub.name));
                }
                let found = self.profile_of(scope, &sub.id, None).await?;
                let Some((sourced, sub_spec)) =
                    found.filter(|(sourced, _)| sourced.part.agent_repository_id == repository)
                else {
                    return Err(PackageError::sub_agent_unavailable(&sub.name));
                };
                let index = out.len();
                out.push(SubAgentPlan {
                    parent,
                    name: sub.name.clone(),
                    sourced,
                });
                let mut below = path.clone();
                below.push(sub.id.clone());
                pending.push((Some(index), below, sub_spec));
            }
        }
        Ok(out)
    }

    /// PKG-SA-2: each sub-agent resolved and checked before anything is installed. A sub-agent
    /// that fails its checks, or needs a pack or approval, refuses the whole add the way the
    /// parent's own outcome would.
    // spec: ordin-desktop/components/PackageCatalogue#PKG-SA-2
    pub(crate) async fn check_sub_agents(
        &self,
        scope: &SourceScope,
        inputs: &PlanInputs,
        plans: Vec<(SubAgentPlan, AgentInstanceId)>,
    ) -> Result<Vec<CheckedSubAgent>, SubAgentRefusal> {
        let ports = &self.inner.ports;
        let mut out = Vec::with_capacity(plans.len());
        for (plan, id) in plans {
            let request = resolve_request(
                scope.clone(),
                &plan.sourced.part.identifier,
                Some(plan.sourced.part.version.clone()),
                inputs,
            );
            let resolved = match ports.resolver.resolve(&request).await {
                Ok(resolved) => resolved,
                Err(error) => {
                    return Err(match map_resolve_error(&error) {
                        Failure::PackMissing(pack_class_label) => {
                            SubAgentRefusal::Outcome(Box::new(AddOutcome::PackMissing {
                                pack_class_label,
                            }))
                        }
                        Failure::Unsafe(_) => {
                            SubAgentRefusal::Outcome(Box::new(AddOutcome::Unsafe))
                        }
                        Failure::Err(error) => SubAgentRefusal::Error(error),
                    })
                }
            };
            let report = ports
                .checker
                .check_for_install(&InstallCheck {
                    plan: resolved.clone(),
                    scope: scope.clone(),
                    agent_instance_id: Some(id),
                    source: None,
                })
                .await
                .map_err(|e| PackageError::check_unavailable(e.to_string()))?;
            match report.verdict {
                InstallVerdict::Clean => {}
                InstallVerdict::Failed => {
                    return Err(SubAgentRefusal::Outcome(Box::new(AddOutcome::Unsafe)))
                }
                InstallVerdict::NeedsItApproval { parts } => {
                    return Err(SubAgentRefusal::Outcome(Box::new(
                        AddOutcome::NeedsItApproval {
                            parts: part_names(&parts),
                        },
                    )))
                }
            }
            out.push(CheckedSubAgent {
                plan,
                id,
                request,
                resolved,
                check_run_id: report.report.check_run_id.to_string(),
            });
        }
        Ok(out)
    }

    /// PKG-SA-2: install the checked sub-agents below `root`, in the workspaces of the root, each
    /// naming the instance that named it. A failure removes the ones already installed, deepest
    /// first, and returns the error.
    // spec: ordin-desktop/components/PackageCatalogue#PKG-SA-2
    pub(crate) async fn install_sub_agents(
        &self,
        root: AgentInstanceId,
        workspace: Option<WorkspaceId>,
        inputs: &PlanInputs,
        checked: Vec<CheckedSubAgent>,
    ) -> Result<Vec<InstalledAgent>, PackageError> {
        let ids: Vec<AgentInstanceId> = checked.iter().map(|c| c.id).collect();
        let mut installed: Vec<AgentInstanceId> = Vec::new();
        let mut out = Vec::new();
        for sub in checked {
            let parent = sub.plan.parent.map(|i| ids[i]).unwrap_or(root);
            let part = &sub.plan.sourced.part;
            let spec = NewInstance {
                id: sub.id,
                workspace,
                display_name: part.name.clone(),
                package_name: slug_from_id(&part.identifier),
                package_version: part.version.clone(),
                repository: Some((part.agent_repository_id, part.commit.clone())),
                identifier: part.identifier.clone(),
                draft: None,
                inputs: PlanInputs {
                    languages: inputs.languages.clone(),
                    locale: inputs.locale.clone(),
                    harness: inputs.harness,
                    choices: Vec::new(),
                },
                request: sub.request,
                plan: sub.resolved,
                check_run_id: sub.check_run_id,
                parent: Some((parent, sub.plan.name.clone())),
            };
            match self.install_new(spec).await {
                Ok(agent) => {
                    installed.push(sub.id);
                    out.push(agent);
                }
                Err(error) => {
                    for id in installed.iter().rev() {
                        let _ = self.remove_instance(*id).await;
                    }
                    return Err(error);
                }
            }
        }
        Ok(out)
    }

    /// PKG-SA-2: the sub-agents an add would add, for the preview.
    pub(crate) fn preview_sub_agents(plans: &[SubAgentPlan]) -> Vec<PreviewSubAgent> {
        plans
            .iter()
            .map(|p| PreviewSubAgent {
                name: p.name.clone(),
                display_name: p.sourced.part.name.clone(),
            })
            .collect()
    }

    /// PKG-SA-3: every sub-agent below `id` that is not removed, deepest first.
    // spec: ordin-desktop/components/PackageCatalogue#PKG-SA-3
    pub(crate) async fn descendants_deepest_first(
        &self,
        id: AgentInstanceId,
    ) -> Result<Vec<InstanceRow>, PackageError> {
        let mut levels: Vec<Vec<InstanceRow>> = Vec::new();
        let mut current = vec![id];
        let mut conn = self.conn().await?;
        // A depth over three cannot be stored (PKG-SA-2); the bound keeps a corrupt store finite.
        for _ in 0..=MAX_DEPTH {
            let mut next_level = Vec::new();
            for parent in &current {
                next_level.extend(store::children_of(&mut conn, *parent).await?);
            }
            if next_level.is_empty() {
                break;
            }
            current = next_level.iter().map(|r| r.id).collect();
            levels.push(next_level);
        }
        Ok(levels.into_iter().rev().flatten().collect())
    }

    /// PKG-SA-4, before the parent changes: the parent's `subAgents` at the version it is updated
    /// to, resolved and checked. Sub-agents still named keep their instances; ones no longer named
    /// are listed for removal. Any failure is `PKG_SUB_AGENT_UNAVAILABLE` and nothing has changed.
    // spec: ordin-desktop/components/PackageCatalogue#PKG-SA-4
    pub(crate) async fn prepare_sub_agent_update(
        &self,
        parent: &InstanceRow,
        version: &str,
    ) -> Result<SubAgentUpdate, PackageError> {
        let Some(repository) = parent.agent_repository_id else {
            return Ok(SubAgentUpdate::default());
        };
        let scope = self.scope_of(parent).await?;
        let spec = self
            .profile_of(&scope, &parent.agent_identifier, Some(version))
            .await?
            .map(|(_, spec)| spec)
            .unwrap_or_default();
        let plans = self
            .resolve_sub_agents(&scope, repository, &parent.agent_identifier, &spec)
            .await?;
        let mut existing = self.descendants_deepest_first(parent.id).await?;
        let mut paired = Vec::with_capacity(plans.len());
        let mut kept = Vec::with_capacity(plans.len());
        for plan in plans {
            let found = existing.iter().position(|row| {
                row.agent_identifier == plan.sourced.part.identifier
                    && row.sub_agent_name.as_deref() == Some(plan.name.as_str())
            });
            let id = match found {
                Some(at) => {
                    kept.push(true);
                    existing.remove(at).id
                }
                None => {
                    kept.push(false);
                    AgentInstanceId::new()
                }
            };
            paired.push((plan, id));
        }
        let names: Vec<String> = paired.iter().map(|(p, _)| p.name.clone()).collect();
        let inputs = PlanInputs {
            languages: parent.workspace_languages.clone(),
            locale: parent.interface_locale.clone(),
            harness: parent.harness,
            choices: Vec::new(),
        };
        let checked = match self.check_sub_agents(&scope, &inputs, paired).await {
            Ok(checked) => checked,
            Err(SubAgentRefusal::Error(error)) if error.retryable => return Err(error),
            Err(_) => {
                let name = names.first().cloned().unwrap_or_default();
                return Err(PackageError::sub_agent_unavailable(&name));
            }
        };
        Ok(SubAgentUpdate {
            checked,
            kept,
            removed: existing,
            inputs: Some(inputs),
        })
    }

    /// PKG-SA-4, after the parent changed: sub-agents no longer named are removed, the ones still
    /// named are updated to the new commit, new ones are added in the parent's workspaces.
    // spec: ordin-desktop/components/PackageCatalogue#PKG-SA-4
    pub(crate) async fn apply_sub_agent_update(
        &self,
        parent: &InstanceRow,
        update: SubAgentUpdate,
    ) -> Result<(), PackageError> {
        for row in &update.removed {
            match self.remove_instance(row.id).await {
                Ok(()) => {}
                // Removed already with a sub-agent above it.
                Err(error) if error.code == "PKG_INSTANCE_UNKNOWN" => {}
                Err(error) => return Err(error),
            }
        }
        let Some(inputs) = update.inputs else {
            return Ok(());
        };
        let workspaces = {
            let mut conn = self.conn().await?;
            store::workspaces_of(&mut conn, parent.id).await?
        };
        let ids: Vec<AgentInstanceId> = update.checked.iter().map(|c| c.id).collect();
        for (sub, kept) in update.checked.into_iter().zip(update.kept) {
            let naming = sub.plan.parent.map(|i| ids[i]).unwrap_or(parent.id);
            if kept {
                self.update_kept_sub_agent(&sub, naming).await?;
                continue;
            }
            let id = sub.id;
            let name = sub.plan.name.clone();
            let part = sub.plan.sourced.part.clone();
            self.install_new(NewInstance {
                id,
                workspace: workspaces.first().copied(),
                display_name: part.name.clone(),
                package_name: slug_from_id(&part.identifier),
                package_version: part.version.clone(),
                repository: Some((part.agent_repository_id, part.commit.clone())),
                identifier: part.identifier.clone(),
                draft: None,
                inputs: inputs.clone(),
                request: sub.request,
                plan: sub.resolved,
                check_run_id: sub.check_run_id,
                parent: Some((naming, name)),
            })
            .await?;
            if workspaces.len() > 1 {
                self.inner
                    .ports
                    .inspector
                    .set_workspaces(id, workspaces.clone())
                    .await
                    .map_err(|e| PackageError::install_failed(e.to_string()))?;
                let mut tx = self.pool()?.begin().await?;
                for workspace in &workspaces[1..] {
                    store::add_membership(&mut tx, id, *workspace).await?;
                }
                tx.commit().await?;
            }
        }
        Ok(())
    }

    /// A sub-agent still named after its parent's update, moved to the new commit.
    async fn update_kept_sub_agent(
        &self,
        sub: &CheckedSubAgent,
        naming: AgentInstanceId,
    ) -> Result<(), PackageError> {
        let ports = &self.inner.ports;
        let lock = self.lock_for(sub.id);
        let _held = lock.lock().await;
        let mut row = self.live_row(sub.id).await?;
        let bundle = ports
            .resolver
            .build(&sub.request)
            .await
            .map_err(|e| PackageError::install_failed(e.to_string()))?;
        let _hold = self.hold_hash(&bundle.plan.plan_hash);
        ports
            .installers
            .update(&InstallRequest {
                agent_instance_id: sub.id,
                harness: row.harness,
                plan_hash: bundle.plan.plan_hash.clone(),
            })
            .await
            .map_err(|e| PackageError::install_failed(e.to_string()))?;
        let inspected = self
            .inspect_and_decide(sub.id, Path::new(&row.agent_folder_path), &bundle, None)
            .await?;
        apply_inspected(&mut row, &bundle, &inspected);
        row.package_version = bundle.plan.root.version.clone();
        row.commit = Some(sub.plan.sourced.part.commit.clone());
        row.status = AgentInstanceStatus::Ready;
        row.parent_instance_id = Some(naming);
        row.sub_agent_name = Some(sub.plan.name.clone());
        let mut tx = self.pool()?.begin().await?;
        self.save(&mut tx, &row).await?;
        store::set_parent(&mut tx, sub.id, naming, &sub.plan.name).await?;
        tx.commit().await?;
        Ok(())
    }
}

/// What an update of a parent does to its sub-agents (PKG-SA-4).
#[derive(Default)]
pub(crate) struct SubAgentUpdate {
    checked: Vec<CheckedSubAgent>,
    /// For each of `checked`: true when it keeps an existing instance.
    kept: Vec<bool>,
    /// Existing sub-agents no longer named, deepest first.
    removed: Vec<InstanceRow>,
    /// None for an instance with no repository, which has no sub-agents to follow.
    inputs: Option<PlanInputs>,
}
