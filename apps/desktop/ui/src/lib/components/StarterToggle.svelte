<script lang="ts">
  import { plainError } from '$lib/errors';
  import { onMount } from 'svelte';
  import { commands } from '$lib/bindings';
  import Toggle from './Toggle.svelte';

  let on = $state(false);
  let error = $state('');

  onMount(async () => {
    try {
      const r = await commands.getStarterFeed();
      if (r.status === 'ok') on = r.data;
    } catch {
      /* outside the desktop app */
    }
  });

  async function change(v: boolean) {
    error = '';
    const r = await commands.setStarterFeed(v);
    if (r.status !== 'ok') {
      error = plainError(r.error).text;
      on = !v;
    }
  }
</script>

<div class="line">
  <Toggle checked={on} label="Also search the built-in list of well-known companies" onchange={change} />
  <span>Also search a built-in list of about 30 well-known companies. They are not your companies, so this adds many jobs you did not ask for. Off unless you turn it on.</span>
</div>
{#if error}<p role="alert">{error}</p>{/if}

<style>
  .line { display: flex; align-items: flex-start; gap: 8px; max-width: 60ch; font-size: 13px; }
  .line :global(.toggle) { margin-top: 2px; }
</style>
