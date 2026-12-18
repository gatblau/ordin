<script lang="ts">
  // A Markdown link to a web address: a real link whose address is always shown after its words, opened
  // in the person's default browser through `app.open_link`, never in this window (SM-WBL-1, SM-WBL-2).
  // Only text is drawn; nothing is set as HTML.
  import type { ServiceError } from '../service-api/types.gen';
  import { appOrNull } from '../views/fixed/util';

  interface Props {
    /** The link's words; when empty or the address itself, the address is shown once. */
    text: string;
    /** An `http:` or `https:` address (`isWebLink`). */
    target: string;
    /** Called with the refusal when the browser could not be opened, or `null` once it opened. */
    onerror?: (error: ServiceError | null) => void;
  }

  let { text, target, onerror }: Props = $props();
  const app = appOrNull();
  // spec: ordin-desktop/components/ScreensModule#SM-WBL-1
  const shown = $derived(text.trim() === '' || text === target ? target : `${text} (${target})`);

  // spec: ordin-desktop/components/ScreensModule#SM-WBL-2
  async function follow(event: MouseEvent): Promise<void> {
    event.preventDefault();
    if (app === null) return;
    const out = await app.local.handle.call('app.open_link', { url: target });
    onerror?.(out.kind === 'error' ? out.error : null);
  }
</script>

<a class="web-link" href={target} rel="noopener noreferrer" onclick={(e) => void follow(e)} onauxclick={(e) => e.preventDefault()}>{shown}</a>

<style>
  .web-link {
    overflow-wrap: anywhere;
  }
</style>
