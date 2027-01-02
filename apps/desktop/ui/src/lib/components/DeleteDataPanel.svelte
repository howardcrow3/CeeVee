<script lang="ts">
  // Settings, Privacy and about: delete everything CeeVee keeps on this computer. Typing the word
  // is the confirmation, because this cannot be undone.
  import { commands } from '$lib/bindings';
  import { plainError } from '$lib/errors';

  let asking = $state(false);
  let typed = $state('');
  let backups = $state(true);
  let busy = $state(false);
  let error = $state('');

  const ready = $derived(typed.trim().toLowerCase() === 'delete');

  function stop() {
    asking = false;
    typed = '';
    backups = true;
    error = '';
  }

  async function wipe() {
    busy = true;
    error = '';
    // CeeVee restarts when this works, so what the screens remember goes first. It is put back if
    // the delete fails, which is the only time anything after the call runs.
    const kept = Object.entries({ ...localStorage });
    localStorage.clear();
    const r = await commands.deleteAllData(backups);
    if (r.status === 'error') {
      for (const [k, v] of kept) localStorage.setItem(k, v);
      error = plainError(r.error).text;
    }
    busy = false;
  }
</script>

<section>
  <h2>Delete all my data</h2>
  <p>This removes everything CeeVee keeps on this computer: your profile, resumes, letters, jobs, applications, contacts, mail and chats. It also signs you out of Gmail and job sites. Your license stays, so you can start again.</p>
  {#if asking}
    <div class="confirm" role="group" aria-label="Delete all my data">
      <label class="check"><input type="checkbox" bind:checked={backups} disabled={busy} title={busy ? 'Deleting' : undefined} /> Delete my backups too</label>
      <p class="note">{backups ? 'This cannot be undone.' : 'Your backups stay, so you can still restore one from Settings, Backups.'} Files you exported to your Documents folder are not deleted.</p>
      <label class="field">Type delete to confirm<input bind:value={typed} autocomplete="off" spellcheck="false" disabled={busy} title={busy ? 'Deleting' : undefined} /></label>
      <div class="row">
        <button class="ghost danger" onclick={wipe} disabled={!ready || busy} aria-busy={busy} title={busy ? 'Deleting' : ready ? undefined : 'Type delete first'}>{busy ? 'Deleting…' : 'Delete and restart'}</button>
        <button class="ghost" onclick={stop} disabled={busy} title={busy ? 'Deleting' : undefined}>Cancel</button>
      </div>
      {#if error}<p role="alert">{error}</p>{/if}
    </div>
  {:else}
    <button class="ghost start" onclick={() => (asking = true)}>Delete all my data…</button>
  {/if}
</section>

<style>
  section { display: flex; flex-direction: column; gap: 10px; }
  p { margin: 0; }
  .start { align-self: flex-start; }
  .confirm { display: flex; flex-direction: column; gap: 10px; padding: 12px; border: 1px solid var(--line); border-radius: 12px; }
  .check { display: flex; gap: 8px; align-items: center; }
  .field { display: flex; align-items: center; justify-content: space-between; gap: 12px; max-width: 420px; }
  .danger:not(:disabled) { color: var(--danger); }
  .row { display: flex; gap: 8px; flex-wrap: wrap; }
</style>
