<script lang="ts">
  import { plainError } from '$lib/errors';
  import { onMount } from 'svelte';
  import { commands, type Diagnostics } from '$lib/bindings';

  let info = $state<Diagnostics | null>(null);
  let busy = $state(false);
  let message = $state('');
  let error = $state('');
  let found = $state<string | null>(null);
  let foundNotes = $state('');

  async function check() {
    busy = true;
    message = '';
    error = '';
    found = null;
    foundNotes = '';
    try {
      const r = await commands.checkForUpdate();
      if (r.status !== 'ok') error = plainError(r.error).text;
      else if (r.data) {
        found = r.data.version;
        foundNotes = r.data.notes ?? '';
      } else message = 'You have the latest version.';
    } catch (e) {
      error = `Could not check for updates: ${String(e)}`;
    }
    busy = false;
  }

  async function install() {
    busy = true;
    error = '';
    message = 'Downloading the update. CeeVee restarts when it is ready.';
    const r = await commands.installUpdate();
    if (r.status !== 'ok') {
      message = '';
      error = `The update did not install. ${plainError(r.error).text}`;
    }
    busy = false;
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
  <h2>Version and updates</h2>
  {#if info}<p class="note">CeeVee version {info.version} on {info.system}.</p>{/if}
  <div class="row">
    {#if found}
      <button onclick={install} disabled={busy}>Install version {found}</button>
    {:else}
      <button class="ghost" onclick={check} disabled={busy} aria-busy={busy}>{busy ? 'Checking…' : 'Check for updates'}</button>
    {/if}
  </div>
  {#if found && foundNotes}
    <div class="whatsnew">
      <p class="note"><strong>What is new in version {found}</strong></p>
      <p class="note">{foundNotes}</p>
    </div>
  {/if}
  {#if message}<p role="status">{message}</p>{/if}
  {#if error}<p role="alert">{error}</p>{/if}
</section>

<style>
  .row { display: flex; gap: 8px; flex-wrap: wrap; }
  .whatsnew .note { white-space: pre-line; margin: 0 0 6px; }
</style>
