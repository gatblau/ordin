// The one menu of the register (SM-RG-57): on **Architecture** in the tree and in the header of the element
// list. An entry chosen in the tree opens the element list, which finds here what it was asked to do; a new
// principle is asked of the screen of the principles.
//
// spec: ordin-desktop/components/ScreensModule#SM-RG-57
// spec: ordin-desktop/components/ScreensModule#SM-RG-69
import { SvelteMap } from 'svelte/reactivity';

import { stripIsolates, t } from '../../i18n/fluent';
import type { Tier } from '../../service-api/register.gen';
import type { RegisterView } from './register-model';

export type RegisterAct = 'add' | 'principle' | 'share' | 'publish' | 'pull' | 'import' | 'leanix' | 'export' | 'copy' | 'pdf' | 'registers' | 'delete';
export interface RegisterEntry {
  act: RegisterAct;
  words: string;
  danger?: boolean;
  /** The entry starts a group, with a line before it. */
  starts?: boolean;
}

/** What is offered now: only "Your draft" is changed, and only a register that is shared is got, and published by who may change it. */
// spec: ordin-desktop/components/ScreensModule#SM-RG-64
// spec: ordin-desktop/components/ScreensModule#SM-RG-73
// spec: ordin-desktop/components/ScreensModule#SM-RG-75
// spec: ordin-desktop/components/ScreensModule#SM-CI-1
export function registerEntries({ register, tier, connected, writes, changes, others, team = false, inStep = false, leanix = false }: { register: string; tier: Tier; connected: boolean; writes: boolean; changes: number; others: number; team?: boolean; inStep?: boolean; leanix?: boolean }): RegisterEntry[] {
  const draft = tier === 'local';
  const groups: RegisterEntry[][] = [
    draft ? [{ act: 'add', words: stripIsolates(t('register-add-element', { register })) }, { act: 'principle', words: stripIsolates(t('register-principle-add', { register })) }] : [],
    [
      ...(draft && !connected && team ? [{ act: 'share' as const, words: t('register-share') }] : []),
      ...(writes && changes > 0 && !inStep ? [{ act: 'publish' as const, words: t('register-publish-open') }] : []),
      ...(connected && !inStep ? [{ act: 'pull' as const, words: t('register-pull') }] : []),
    ],
    [
      ...(draft ? [{ act: 'import' as const, words: t('register-import') }] : []),
      ...(draft && leanix ? [{ act: 'leanix' as const, words: t('register-leanix') }] : []),
      { act: 'export', words: t('register-export') },
      ...(draft && others > 0 ? [{ act: 'copy' as const, words: t('register-copy') }] : []),
    ],
    [{ act: 'pdf', words: t('register-save-report') }, { act: 'registers', words: t('register-registers') }],
    draft ? [{ act: 'delete', words: t('register-delete-many'), danger: true }] : [],
  ];
  return groups.filter((g) => g.length > 0).flatMap((g, n) => g.map((e, at) => (n > 0 && at === 0 ? { ...e, starts: true } : e)));
}

/** The view that does an act; `null` is the element list. */
export const viewOf = (act: RegisterAct): RegisterView | null => (act === 'principle' ? 'principles' : null);

const asked = new SvelteMap<string, RegisterAct>();
const keyOf = (backend: string, workspaceId: string): string => `${backend}:${workspaceId}`;
export const askRegister = (backend: string, workspaceId: string, act: RegisterAct): void => void asked.set(keyOf(backend, workspaceId), act);
export const askedOf = (backend: string, workspaceId: string): RegisterAct | null => asked.get(keyOf(backend, workspaceId)) ?? null;
export const answered = (backend: string, workspaceId: string): void => void asked.delete(keyOf(backend, workspaceId));

/** A target, a pattern or a principle to open on its own screen. */
const wanted = new SvelteMap<string, { view: RegisterView; id: string }>();
export const askRecord = (backend: string, workspaceId: string, one: { view: RegisterView; id: string }): void => void wanted.set(keyOf(backend, workspaceId), one);
export const askedRecordOf = (backend: string, workspaceId: string): { view: RegisterView; id: string } | null => wanted.get(keyOf(backend, workspaceId)) ?? null;
export const recordOpened = (backend: string, workspaceId: string): void => void wanted.delete(keyOf(backend, workspaceId));
