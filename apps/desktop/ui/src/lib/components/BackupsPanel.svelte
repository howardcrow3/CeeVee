<script lang="ts">
  import { plainError } from '$lib/errors';
  // Settings, Backups: a copy of the CeeVee database on a schedule (weekly on Sunday at 2 AM by
  // default, keeping 10), when it last ran and whether it worked, and Back up now.
  import { onMount } from 'svelte';
  import { commands, type BackupView_Serialize, type BackupSettingsView_Serialize } from '$lib/bindings';
  import { WEEKDAYS, parseTime, scheduleLabel, sizeLabel, timeValue, whenLabel } from '$lib/backups';

  let view = $state<BackupView_Serialize | null>(null);
  let error = $state('');
  let saved = $state('');
  let busy = $state(false);

  onMount(async () => {
    try {
      const r = await commands.backupStatus();
      if (r.status === 'ok') view = r.data;
      else error = plainError(r.error).text;
    } catch {
      // Running outside the desktop app.
    }
  });

  async function save(change: Partial<BackupSettingsView_Serialize>) {
    if (!view) return;
    error = '';
    saved = '';
    const r = await commands.setBackupSettings({ ...view.settings, ...change });
    if (r.status === 'ok') {
      view = r.data;
      saved = 'Saved.';
    } else error = plainError(r.error).text;
  }

  async function now() {
    busy = true;
    error = '';
    saved = '';
    const r = await commands.backUpNow();
    if (r.status === 'ok') view = r.data;
    else {
      error = plainError(r.error).text;
      const again = await commands.backupStatus();
      if (again.status === 'ok') view = again.data;
    }
    busy = false;
  }

  async function choose() {
    const r = await commands.chooseBackupFolder();
    if (r.status === 'error') error = plainError(r.error).text;
    else if (r.data) await save({ folder: r.data });
  }

  async function reveal() {
    const r = await commands.openBackupFolder();
    if (r.status === 'error') error = plainError(r.error).text;
  }

  // Restoring: pick one, read what will happen, then confirm. CeeVee restarts at the end.
  let picked = $state<{ path: string; label: string } | null>(null);
  let restoring = $state(false);

  function pick(path: string, label: string) {
    error = '';
    saved = '';
    picked = { path, label };
  }

  async function pickFile() {
    const r = await commands.chooseBackupFile();
    if (r.status === 'error') error = plainError(r.error).text;
    else if (r.data) pick(r.data, r.data.split(/[\\/]/).pop() ?? r.data);
  }

  async function restore() {
    if (!picked) return;
    restoring = true;
    error = '';
    const r = await commands.restoreBackup(picked.path);
    // When it works CeeVee restarts, so only a failure gets here.
    if (r.status === 'error') error = plainError(r.error).text;
    restoring = false;
    picked = null;
  }

  function setTime(value: string) {
    const t = parseTime(value);
    if (t) save(t);
  }

  function setKeep(value: string) {
    const n = Number(value);
    if (Number.isInteger(n)) save({ keep: n });
  }
</script>

<section>
  <h2>Back up your data</h2>
  {#if view}
    {@const s = view.settings}
    <div class="status">
      <p>
        <strong>Last backup:</strong>
        {view.lastSuccess ? `${whenLabel(view.lastSuccess)}${view.lastBytes != null ? ` (${sizeLabel(view.lastBytes)})` : ''}` : 'Not backed up yet'}
      </p>
      {#if view.lastError}
        <p role="alert">The backup on {whenLabel(view.lastAttempt)} didn't work: {view.lastError}{s.frequency !== 'off' ? ' CeeVee will try again within the hour.' : ''}</p>
      {:else if view.lastSuccess}
        <p class="note">It worked.</p>
      {/if}
      <p><strong>Next backup:</strong> {view.nextRun ? whenLabel(view.nextRun) : 'Not scheduled'}</p>
      <div class="row">
        <button onclick={now} disabled={busy} aria-busy={busy}>{busy ? 'Backing up…' : 'Back up now'}</button>
        <span class="note">{scheduleLabel(s)}</span>
      </div>
    </div>

    <label class="field">How often
      <select value={s.frequency} onchange={(e) => save({ frequency: e.currentTarget.value })}>
        <option value="daily">Every day</option>
        <option value="weekly">Every week</option>
        <option value="monthly">Every month</option>
        <option value="off">Off (only when I press Back up now)</option>
      </select>
    </label>
    {#if s.frequency === 'weekly'}
      <label class="field">Day
        <select value={String(s.weekday)} onchange={(e) => save({ weekday: Number(e.currentTarget.value) })}>
          {#each WEEKDAYS as d, i (d)}<option value={String(i)}>{d}</option>{/each}
        </select>
      </label>
    {:else if s.frequency === 'monthly'}
      <label class="field">Day of the month
        <select value={String(s.dayOfMonth)} onchange={(e) => save({ dayOfMonth: Number(e.currentTarget.value) })}>
          {#each Array.from({ length: 28 }, (_, i) => i + 1) as d (d)}<option value={String(d)}>{d}</option>{/each}
        </select>
      </label>
    {/if}
    {#if s.frequency !== 'off'}
      <label class="field">Time<input type="time" value={timeValue(s.hour, s.minute)} onchange={(e) => setTime(e.currentTarget.value)} /></label>
    {/if}
    <label class="field">Backups to keep<input type="number" min="1" max="100" value={s.keep} onchange={(e) => setKeep(e.currentTarget.value)} /></label>
    <p class="note">If your computer is off or CeeVee isn't running at backup time, CeeVee backs up the next time it starts. Once there are more backups than you keep, the oldest are deleted.</p>

    <h3>Folder</h3>
    <p class="path">{view.folder}</p>
    <div class="row">
      <button class="ghost" onclick={choose}>Choose folder…</button>
      {#if s.folder}<button class="ghost" onclick={() => save({ folder: null })}>Use CeeVee's folder</button>{/if}
      <button class="ghost" onclick={reveal}>Show in folder</button>
    </div>
    {#if view.cloudService}
      <p class="note">This folder is synced by {view.cloudService}, so your backups are copied to {view.cloudService} as well as kept on this computer.</p>
    {/if}
    <p class="note">Each backup is a full copy of your CeeVee database. An external drive keeps your backups safe if this computer's disk fails.</p>

    {#if view.backups.length}
      <h3>Backups in the folder</h3>
      <ul class="files">
        {#each view.backups as f (f.name)}
          <li>
            <span>{whenLabel(f.taken)}</span><span class="note size">{sizeLabel(f.bytes)}</span>
            <button class="ghost" aria-label="Restore the backup from {whenLabel(f.taken)}" disabled={restoring} title={restoring ? 'A backup is being restored' : undefined}
              onclick={() => pick(f.path, whenLabel(f.taken))}>Restore</button>
          </li>
        {/each}
      </ul>
    {/if}

    <h3>Restore a backup</h3>
    {#if picked}
      <div class="confirm" role="group" aria-label="Restore this backup">
        <p><strong>Restore the backup {picked.label}?</strong></p>
        <p>Your jobs, applications, documents, profile and settings go back to how they were in that backup. Anything you added since is replaced. CeeVee backs up what you have now first, then restarts. Your license stays as it is.</p>
        <div class="row">
          <button onclick={restore} disabled={restoring} aria-busy={restoring} title={restoring ? 'A backup is being restored' : undefined}>{restoring ? 'Restoring…' : 'Restore and restart'}</button>
          <button class="ghost" onclick={() => (picked = null)} disabled={restoring} title={restoring ? 'A backup is being restored' : undefined}>Cancel</button>
        </div>
      </div>
    {:else}
      <p class="note">{view.backups.length ? 'Press Restore beside a backup above, or pick a backup file from somewhere else, such as an external drive or your old computer.' : 'Pick a backup file, such as one from an external drive or your old computer.'}</p>
      <div class="row"><button class="ghost" onclick={pickFile}>Restore from a file…</button></div>
    {/if}
    {#if saved}<p class="note" role="status">{saved}</p>{/if}
  {/if}
  {#if error}<p role="alert">{error}</p>{/if}
</section>

<style>
  section { display: flex; flex-direction: column; gap: 12px; max-width: 760px; }
  .row { display: flex; gap: 8px; flex-wrap: wrap; align-items: center; }
  .field { display: flex; justify-content: space-between; align-items: center; gap: 12px; max-width: 420px; }
  .path { font-family: ui-monospace, monospace; font-size: 12px; word-break: break-all; margin: 0; }
  .files { list-style: none; padding: 0; margin: 0; }
  .files li { display: flex; align-items: center; gap: 12px; padding: 4px 0; }
  .files .size { margin-left: auto; }
  .confirm { display: flex; flex-direction: column; gap: 8px; padding: 12px; border: 1px solid var(--line); border-radius: 12px; }
  .confirm p { margin: 0; }
  .status p { margin: 4px 0; }
  input[type='number'] { width: 72px; }
</style>
