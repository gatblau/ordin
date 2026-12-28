// What a person may do about how one item stands against one principle (SM-RG-41): the entries of the row's ⋯
// menu, on the principle's page and on the item's card (SM-RG-42), and the forms they open. Nothing is
// written before an entry is chosen.
//
// spec: ordin-desktop/components/ScreensModule#SM-RG-41
import { stripIsolates, t } from '../../i18n/fluent';
import type { CoreType, PlanningOut, Strength } from '../../service-api/register.gen';
import type { ServiceError } from '../../service-api/types.gen';
import { type Entry, type LineStart, type PrincipleRow, savePlanning } from './planning-model';
import { outcome, type RegisterHandle } from './register-model';

/** A form about one row; `StandingForm.svelte` draws it. */
export type StandingFormOf =
  | { kind: 'assessment' | 'exception'; row: PrincipleRow; was: PlanningOut | null }
  | { kind: 'line'; start: LineStart; type: CoreType | null };

export interface StandingActs {
  handle: () => RegisterHandle;
  open: (form: StandingFormOf) => void;
  /** Runs one write, then reads again what is drawn or shows why it was refused. */
  act: (run: () => Promise<{ error: ServiceError | null }>) => void;
  /** A record could not be read, or could, and an earlier refusal goes. */
  read: (error: ServiceError | null) => void;
}

/** The entries of the menu of one row. */
export function standingEntries(row: PrincipleRow, strength: Strength, on: StandingActs): Entry[] {
  const { assessment, exception, element, principle, second } = row;
  const under = { kind: 'principle_assessment', principle: principle.id, element: element.id };
  // Kept in the register, so without the marks that keep a name's direction apart on the screen.
  const note = stripIsolates(t('register-principle-departs-from', { principle: principle.name }));
  const remove = (id: string) => () => on.act(async () => outcome(await on.handle().call('register.delete', { id })));
  /** The record behind a row, with its version; `null` when it cannot be read, which is then said. */
  const recordOf = async (id: string): Promise<PlanningOut | null> => {
    const got = outcome(await on.handle().call('register.get_planning', { tier: 'local', id }));
    on.read(got.error);
    return got.value?.record ?? null;
  };
  const openWith = async (kind: 'assessment' | 'exception', id: string | undefined): Promise<void> => {
    const was = id === undefined ? null : await recordOf(id);
    if (id === undefined || was !== null) on.open({ kind, row, was });
  };
  const confirmAgain = async (id: string): Promise<void> => {
    const was = await recordOf(id);
    if (was !== null) on.act(() => savePlanning(on.handle(), {}, was));
  };
  return [
    ...(row.suggestion !== null ? [{ label: 'register-assess-follows', run: () => on.act(() => savePlanning(on.handle(), { ...under, result: 'follows', note: null }, null)) }] : []),
    ...(assessment !== null && (assessment.made_by === 'agent' || assessment.earlier_wording) ? [{ label: 'register-assess-confirm', run: () => void confirmAgain(assessment.id) }] : []),
    { label: 'register-assess', run: () => void openWith('assessment', assessment?.id) },
    ...(row.result === 'departs' || row.result === 'departs_explained'
      ? [{ label: 'register-role-to-target', run: () => on.open({ kind: 'line', start: { was: null, fields: { outcome: 'change', item: element.id, note } }, type: element.core_type }) }]
      : []),
    ...(strength !== 'should' && exception === null ? [{ label: 'register-exception-record', run: () => void openWith('exception', undefined) }] : []),
    ...(strength !== 'should' && exception !== null
      ? [{ label: 'register-exception-edit', run: () => void openWith('exception', exception.id) }, { label: 'register-exception-remove', run: remove(exception.id), danger: true }]
      : []),
    ...(assessment !== null ? [{ label: 'register-assess-remove', run: remove(assessment.id), danger: true }] : []),
    ...(second !== null ? [{ label: 'register-assess-remove-second', run: remove(second), danger: true }] : []),
  ];
}
