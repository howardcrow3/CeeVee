<script lang="ts">
  import { plainError } from '$lib/errors';
  import { onMount } from 'svelte';
  import { commands, type UpdateInfo } from '$lib/bindings';

  // CeeVee checks for updates on its own (see updater.rs); this shows what the last check found.
  // Asking needs no network, so it is done often and whenever the window comes back into view.
  let update = $state<UpdateInfo | null>(null);
  let dismissed = $state<string | null>(null);
  let busy = $state(false);
  let error = $state('');

  async function refresh() {
    try {
      update = await commands.pendingUpdate();
    } catch {
      // Running outside the desktop app: nothing to show.
    }
  }

  async function install() {
    busy = true;
    error = '';
    const r = await commands.installUpdate();
    if (r.status !== 'ok') error = `The update did not install. ${plainError(r.error).text}`;
    busy = false;
  }

  onMount(() => {
    refresh();
    const timer = window.setInterval(refresh, 60_000);
    const onVisible = () => { if (!document.hidden) refresh(); };
    document.addEventListener('visibilitychange', onVisible);
    return () => { window.clearInterval(timer); document.removeEventListener('visibilitychange', onVisible); };
  });
</script>

{#if update && dismissed !== update.version}
  <div class="banner" role="status">
    <span>{busy ? 'Downloading the update. CeeVee restarts when it is ready.' : error || `CeeVee ${update.version} is available.`}</span>
    <span class="row">
      <button onclick={install} disabled={busy} aria-busy={busy}>Install and restart</button>
      <button class="ghost" onclick={() => (dismissed = update?.version ?? null)} disabled={busy}>Later</button>
    </span>
  </div>
{/if}

<style>
  .banner { display: flex; justify-content: space-between; gap: 16px; align-items: baseline; border: 1px solid var(--accent); background: var(--surface); padding: 12px 16px; }
  .row { display: flex; gap: 8px; flex-shrink: 0; }
</style>
