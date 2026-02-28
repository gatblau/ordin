// **Import workflow…** (ScreensModule.md SM-WF-5): the person's chosen file is read with the WebView's file
// input, as a language file is (SM-LG-5), so no path crosses to the core. A file larger than 1,048,576 bytes
// is not read and nothing is sent; otherwise `workflows.import` is sent and the imported workflow's screen
// opens with the check's notices at its top.
//
// spec: ordin-desktop/components/ScreensModule#SM-WF-5
import { t } from '../i18n/fluent';
import type { ServiceError } from '../service-api/types.gen';
import type { BackendState } from '../store/backend-state.svelte';
import { keepImportNotices } from '../views/authoring/workflow.svelte';
import type { AppContext } from './context';
import { openScreen } from './open-item';
import { makeKey } from './screens';

/** The largest workflow file read (SA-SM-WF-04). */
export const WORKFLOW_FILE_MAX_BYTES = 1_048_576;
/** What the file input accepts. */
export const WORKFLOW_FILE_ACCEPT = '.yaml,.yml';

/** A refusal drawn where the import was chosen: the service's error, or the screens' own size sentence. */
export type ImportRefusal = { error: ServiceError } | { tooLarge: string };

export async function importWorkflowFile(app: AppContext | null, backend: BackendState, workspaceId: string, file: File): Promise<ImportRefusal | null> {
  if (file.size > WORKFLOW_FILE_MAX_BYTES) return { tooLarge: t('workflow-import-too-large') };
  const yaml = await file.text();
  const out = await backend.handle.call('workflows.import', { workspace_id: workspaceId, file_name: file.name, yaml });
  if (out.kind === 'error') return { error: out.error };
  keepImportNotices(out.result.workflow_id, out.result.check.notices);
  if (app !== null) openScreen(app, backend.id, workspaceId, makeKey('workflow', out.result.workflow_id), { title: file.name });
  return null;
}

/** Opens the system's file picker through a file input and hands the chosen file on. */
export function pickWorkflowFile(onfile: (file: File) => void): void {
  const input = document.createElement('input');
  input.type = 'file';
  input.accept = WORKFLOW_FILE_ACCEPT;
  input.addEventListener('change', () => {
    const file = input.files?.[0];
    if (file !== undefined) onfile(file);
  });
  input.click();
}
