// SM-FBR-6: the place line of an approval card for a coding run's command names the repository and the
// run's branch instead of the folder path. The card carries only the folder (`runs_in`) and the run that
// asked; the run's coding task (`runs.get` → `coding_task_id`, `projects.coding_task`) gives the branch and
// the project, whose name is the repository's. Any other card, or any refusal on the way, keeps the folder.
//
// spec: ordin-desktop/components/ScreensModule#SM-FBR-6
import type { ApprovalCard } from '../service-api/types.gen';
import type { Handle } from '../views/fixed/util';
import { ensureProject } from '../views/engineering/projects';

export interface CodingPlace {
  repository: string;
  branch: string;
}

export async function codingPlaceOf(handle: Handle, card: ApprovalCard): Promise<CodingPlace | null> {
  if (card.content?.kind !== 'command' || card.asked_by.kind !== 'run') return null;
  const run = await handle.call('runs.get', { run_id: card.asked_by.run_id });
  if (run.kind === 'error' || run.result.coding_task_id === null || run.result.coding_task_id === undefined) return null;
  const task = await handle.call('projects.coding_task', { task_id: run.result.coding_task_id });
  if (task.kind === 'error' || task.result.branch === '') return null;
  const project = await ensureProject(handle, task.result.project_id);
  if (!project.ok) return null;
  return { repository: project.project.display_name, branch: task.result.branch };
}
