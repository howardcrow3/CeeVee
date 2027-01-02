<script lang="ts">
  // Settings, General: whether CeeVee opens when the person signs in to the computer.
  import { onMount } from 'svelte';
  import { commands } from '$lib/bindings';
  import { plainError } from '$lib/errors';
  import Toggle from './Toggle.svelte';

  let on = $state<boolean | null>(null);
  let error = $state('');

  onMount(async () => {
    try {
      const r = await commands.openAtLogin();
      if (r.status === 'ok') on = r.data;
      else error = plainError(r.error).text;
    } catch {
      // Running outside the desktop app.
    }
  });

  async function set(value: boolean) {
    error = '';
    const r = await commands.setOpenAtLogin(value);
    if (r.status === 'ok') on = r.data;
    else {
      on = !value;
      error = plainError(r.error).text;
    }
  }
</script>

{#if on !== null || error}
  <section>
    <h2>Startup</h2>
    {#if on !== null}
      <div class="row"><Toggle bind:checked={on} label="Open CeeVee when I sign in to this computer" onchange={set} /><span>Open CeeVee when I sign in to this computer</span></div>
      <p class="note">It opens quietly in the background, so scheduled searches and backups run without you opening it.</p>
    {/if}
    {#if error}<p role="alert">{error}</p>{/if}
  </section>
{/if}

<style>
  section { display: flex; flex-direction: column; gap: 8px; }
  .row { display: flex; gap: 10px; align-items: center; }
  p { margin: 0; }
</style>
