<script lang="ts">
  import { downloads, view } from '$lib/downloads.svelte';
  import { matches } from '$lib/turtlebox/tb-downloads.js';
  import DownloadRow from './DownloadRow.svelte';

  /** Toolbar button with a count badge while downloads run, and the Downloads popover. Hidden until there is something to show. */
  let open = $state(false);
  let query = $state('');
  let root: HTMLElement | undefined = $state();

  // Overall progress of the running downloads, so the button itself shows how far along they are.
  let pct = $derived.by(() => {
    const run = view.items.filter((i) => i.state === 'running' || i.state === 'queued');
    const total = run.reduce((n, i) => n + i.total, 0);
    if (total <= 0) return 0;
    return Math.min(100, Math.floor((run.reduce((n, i) => n + i.done, 0) / total) * 100));
  });

  let ongoing = $derived(view.items.filter((i) => ['queued', 'running', 'paused'].includes(i.state) && matches(i, query)));
  let completed = $derived(
    view.items.filter((i) => !['queued', 'running', 'paused'].includes(i.state) && matches(i, query)).sort((a, b) => b.finishedAt - a.finishedAt)
  );
  // Close on its own when everything is cleared, so the button disappears with it.
  $effect(() => {
    if (view.items.length === 0) open = false;
  });

  function onkey(e: KeyboardEvent) {
    if (e.key === 'Escape') open = false;
  }
  function onpoint(e: MouseEvent) {
    if (open && root && !root.contains(e.target as Node)) open = false;
  }
</script>

<svelte:window onkeydown={onkey} onmousedown={onpoint} />

{#if view.items.length > 0}
  <div class="dlbar"><div class="tb-dl-anchor" bind:this={root}>
    <button type="button" class="tb-dl-btn" data-active={view.active > 0} aria-expanded={open} aria-haspopup="dialog" aria-label="Downloads, {view.active} active" title="Downloads" onclick={() => (open = !open)}>
      {#if view.active > 0}
        <svg class="tb-dl-ring" viewBox="0 0 36 36" aria-hidden="true"><circle class="tb-dl-track" cx="18" cy="18" r="15" /><circle class="tb-dl-fill" cx="18" cy="18" r="15" pathLength="100" stroke-dasharray="{pct} 100" /></svg>
        <svg class="tb-dl-arrow" viewBox="0 0 16 16" aria-hidden="true"><path d="M8 2v8M4.5 7 8 10.5 11.5 7M3 13.5h10" /></svg>
        <span class="tb-dl-pct">{pct}%</span>
      {:else}
        <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M8 2v8M4.5 7 8 10.5 11.5 7M3 13.5h10" /></svg>
      {/if}
    </button>
    {#if open}
      <div class="tb-dl" role="dialog" aria-label="Downloads">
        <div class="tb-dl-head">
          <h2>Downloads</h2>
          <button type="button" class="tb-dl-act" aria-label="Close downloads" onclick={() => (open = false)}><svg viewBox="0 0 12 12" aria-hidden="true"><path d="M3 3l6 6M9 3l-6 6" /></svg></button>
        </div>
        <input class="tb-dl-filter" type="search" placeholder="Filter downloads..." aria-label="Filter downloads" bind:value={query} />
        {#if ongoing.length > 0}
          <div class="tb-dl-group">
            <div class="tb-dl-glabel">Ongoing</div>
            {#each ongoing as item (item.id)}<DownloadRow {item} />{/each}
          </div>
        {/if}
        {#if completed.length > 0}
          <div class="tb-dl-group">
            <div class="tb-dl-glabel">Completed <button type="button" class="tb-dl-link" onclick={() => downloads.clearCompleted()}>Clear all</button></div>
            {#each completed as item (item.id)}<DownloadRow {item} />{/each}
          </div>
        {/if}
        {#if ongoing.length === 0 && completed.length === 0}<div class="tb-dl-empty">Nothing matches.</div>{/if}
      </div>
    {/if}
  </div></div>
{/if}

<style>
  /* In the page flow (a right-aligned row above the page), so it never covers a page's own buttons. */
  .dlbar { display: flex; justify-content: flex-end; margin: -10px 0 -6px; position: relative; z-index: 30; }
  .tb-dl-anchor { position: relative; }
</style>
