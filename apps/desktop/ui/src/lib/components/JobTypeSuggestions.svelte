<script lang="ts">
  import { plainError } from '$lib/errors';
  import { onMount } from 'svelte';
  import { commands, type JobTypeSuggestion } from '$lib/bindings';

  /** Called after a suggestion became a job type, so the page can reload. */
  let { onadded, heading = 'Job types CeeVee suggests' }: { onadded?: () => void; heading?: string } = $props();

  let items = $state<JobTypeSuggestion[]>([]);
  let busy = $state('');
  let error = $state('');

  async function load() {
    try {
      const r = await commands.suggestJobTypes();
      if (r.status === 'ok') items = r.data;
    } catch {
      /* outside the desktop app: no suggestions */
    }
  }
  onMount(load);

  async function add(s: JobTypeSuggestion) {
    busy = s.title;
    error = '';
    const r = await commands.createCategory({
      id: 0, name: s.name, titles: [s.title], keywords: [], locations: [], remote_ok: true,
      avoid: [], min_pay: 0, remote_only: false, active: true
    });
    busy = '';
    if (r.status === 'ok') {
      items = items.filter((i) => i.title !== s.title);
      onadded?.();
    } else error = plainError(r.error).text;
  }

  async function dismiss(s: JobTypeSuggestion) {
    error = '';
    const r = await commands.dismissJobTypeSuggestion(s.title);
    if (r.status === 'ok') items = items.filter((i) => i.title !== s.title);
    else error = plainError(r.error).text;
  }
</script>

{#if items.length > 0}
  <section class="suggest" aria-label={heading}>
    <h2>{heading}</h2>
    <p class="note">Jobs only show up when they fit a job type. These come from your job emails, applications and profile. Add the ones you want, or tell CeeVee in chat.</p>
    <ul>
      {#each items as s (s.title)}
        <li>
          <span><b>{s.name}</b> <span class="note">{s.why}</span></span>
          <span class="acts">
          <button class="btn" aria-label={`Dismiss ${s.name}`} disabled={busy !== ''} title={busy !== '' ? 'Adding a job type' : 'Stop suggesting this job type'} onclick={() => dismiss(s)}>Dismiss</button>
          <button class="btn" aria-label={`Add ${s.name} as a job type`} disabled={busy !== ''} title={busy !== '' ? 'Adding a job type' : undefined} onclick={() => add(s)}>Add</button>
          </span>
        </li>
      {/each}
    </ul>
    {#if error}<p role="alert">{error}</p>{/if}
  </section>
{/if}

<style>
  .suggest { border: 0; box-shadow: var(--sheen), var(--elev-1); background: var(--surface); padding: 16px; display: flex; flex-direction: column; gap: 8px; margin-bottom: 16px; }
  h2 { margin: 0; font-size: 14px; }
  ul { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 6px; }
  .acts { display: flex; gap: 6px; }
  li { display: flex; justify-content: space-between; align-items: center; gap: 12px; }
</style>
