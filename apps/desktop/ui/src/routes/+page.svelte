<script lang="ts">
  import { daysOfUse, tip } from '$lib/tips.svelte';
  import { onMount } from 'svelte';
  import { goto } from '$app/navigation';
  import { resolve } from '$app/paths';
  import TbStatTiles from '$lib/turtlebox/TbStatTiles.svelte';
  import ExtensionNudge from '$lib/components/ExtensionNudge.svelte';
  import TbPanelHead from '$lib/turtlebox/TbPanelHead.svelte';
  import { loadChatContext, type ChatContext } from '$lib/chat';
  import { commands } from '$lib/bindings';
  import { homeTiles, bestMatches, pipelineLine } from '$lib/home';
  import { statusLabel } from '$lib/applications';

  let c = $state<ChatContext>({ jobs: [], applications: [], jobTypes: [], waiting: 0 });
  let loaded = $state(false);
  onMount(async () => {
    c = await loadChatContext();
    loaded = true;
    if (c.jobs.length > 0) tip('ask-best');
    if (daysOfUse() >= 1) tip('keeps-searching');
    if (daysOfUse() >= 7) {
      const b = await commands.backupStatus().catch(() => null);
      if (b?.status === 'ok' && !b.data.settings.folder && !b.data.cloudService) tip('backup-folder');
    }
  });
  const go = (p: string) => {
    const [path, query] = p.split('?');
    // The path goes through resolve(); only the ?open=<id> query is added after it.
    // eslint-disable-next-line svelte/no-navigation-without-resolve
    void goto(resolve(path as '/') + (query ? `?${query}` : ''));
  };
  let tiles = $derived(homeTiles(c, go));
  let best = $derived(bestMatches(c));
  let pipeline = $derived(pipelineLine(c));
</script>

<header class="head"><div><h1>Welcome back</h1><p class="sub">Everything about your job search, in one place.</p></div>
</header>

<ExtensionNudge />
<TbStatTiles {tiles} />

<div class="two">
  <section class="tb-section" aria-label="Best new matches">
    <TbPanelHead icon="briefcase" title="Best new matches" sub="Sorted by fit to your job types">
      {#snippet tools()}<button class="link" onclick={() => go('/jobs')}>All jobs</button>{/snippet}
    </TbPanelHead>
    {#if best.length}
      <ul class="list">
        {#each best as j, i (i)}
          <li><button class="row" onclick={() => go(`/jobs?open=${j.id}`)}><b>{j.title}</b><small>{j.company ?? ''}{j.score != null ? ` · ${Math.round(j.score)}% fit` : ''}</small></button></li>
        {/each}
      </ul>
    {:else if loaded}
      <p class="mut">No jobs yet. Add a job type, then search from the Jobs page.</p>
    {/if}
  </section>
  <section class="tb-section" aria-label="Your applications">
    <TbPanelHead icon="kanban" title="Your applications" sub={pipeline || 'Nothing tracked yet'} tone="info">
      {#snippet tools()}<button class="link" onclick={() => go('/applications')}>Board</button>{/snippet}
    </TbPanelHead>
    {#if c.applications.length}
      <ul class="list">
        {#each c.applications.slice(0, 4) as a, i (i)}
          <li><button class="row" onclick={() => go(`/applications?open=${a.id}`)}><b>{a.title}</b><small>{a.company ?? ''} · {statusLabel(a.status)}</small></button></li>
        {/each}
      </ul>
    {:else if loaded}
      <p class="mut">Applications you add or find in your mail show up here.</p>
    {/if}
  </section>
</div>

<style>
  :global(.tb-stat-tiles) { grid-template-columns: repeat(auto-fit, minmax(150px, 1fr)); }
  .head { display: flex; justify-content: space-between; align-items: flex-start; gap: 16px; }
  .sub, .mut { color: var(--muted); }
  .two { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 18px; }
  .list { list-style: none; margin: 0; padding: 0; display: grid; gap: 2px; }
  .list li { display: grid; border-radius: 12px; }
  .row { all: unset; box-sizing: border-box; display: grid; padding: 8px 10px; border-radius: 12px; cursor: pointer; }
  .row:focus-visible { outline: 2px solid var(--focus-ring); outline-offset: -2px; }
  .list li:hover { background: var(--raised-2); box-shadow: var(--sheen), var(--elev-1); }
  .list b { color: var(--ink); font-weight: 550; }
  .list small { color: var(--muted); font-size: 12px; }
</style>
