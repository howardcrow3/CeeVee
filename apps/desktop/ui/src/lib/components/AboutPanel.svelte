<script lang="ts">
  import { plainError } from '$lib/errors';
  import { onMount } from 'svelte';
  import { openHelp } from '$lib/help-ui.svelte';
  import { closeSettings } from '$lib/settings-ui.svelte';
  import { commands, type Diagnostics } from '$lib/bindings';

  let info = $state<Diagnostics | null>(null);
  let error = $state('');

  async function openPage(which: 'privacy' | 'terms') {
    const r = await commands.openInfoPage(which);
    if (r.status !== 'ok') error = plainError(r.error).text;
  }

  async function openLogs() {
    const r = await commands.openLogFolder();
    if (r.status !== 'ok') error = plainError(r.error).text;
  }

  onMount(async () => {
    try {
      const r = await commands.diagnostics();
      if (r.status === 'ok') info = r.data;
    } catch {
      // Running outside the desktop app.
    }
  });
</script>

<section>
  <h2>About CeeVee</h2>
  {#if info}<p class="note">Version {info.version} on {info.system}. Updates are under General.</p>{/if}
  <div class="row">
    <button class="ghost" onclick={openLogs}>Open log folder</button>
  </div>
  <div class="row">
    <button class="ghost" onclick={() => { closeSettings(); openHelp(); }}>Help</button>
    <button class="ghost" onclick={() => openPage('privacy')}>Privacy notice</button>
    <button class="ghost" onclick={() => openPage('terms')}>Terms of use</button>
  </div>
  <p class="note">
    CeeVee keeps a small log on this computer to help fix problems. It holds no resume, job or email
    text, and it is never sent anywhere unless you send it to support yourself.
  </p>
  {#if error}<p role="alert">{error}</p>{/if}
</section>

<style>
  section { display: flex; flex-direction: column; gap: 16px; max-width: 760px; margin-top: 24px; }
  .row { display: flex; gap: 8px; flex-wrap: wrap; }
</style>
