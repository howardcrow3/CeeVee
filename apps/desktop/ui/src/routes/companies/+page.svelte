<script lang="ts">
  import { onMount } from 'svelte';
  import { commands, type CompanyLine } from '$lib/bindings';
  import { addedMessage, boardLine, boardSystems, isLink } from '$lib/companies';
  import AddBoard from '$lib/components/AddBoard.svelte';
  import EmptyState from '$lib/components/EmptyState.svelte';
  import StarterToggle from '$lib/components/StarterToggle.svelte';

  let items = $state<CompanyLine[]>([]);
  let loaded = $state(false);
  let error = $state('');
  let message = $state('');
  let name = $state('');
  let link = $state('');
  let busy = $state(false);

  async function load() {
    try {
      const r = await commands.listCompanies();
      if (r.status === 'ok') items = r.data;
      else error = r.error;
    } catch (e) {
      error = `Running outside the desktop app: ${String(e)}`;
    } finally {
      loaded = true;
    }
  }
  onMount(load);

  async function add() {
    error = message = '';
    busy = true;
    const typed = name.trim();
    const r = await commands.addCompany(typed, isLink(typed) || link.trim() === '' ? null : link.trim());
    busy = false;
    if (r.status !== 'ok') {
      error = r.error;
      return;
    }
    message = addedMessage(r.data);
    name = link = '';
    await load();
  }

  async function stop(c: CompanyLine) {
    error = message = '';
    const r = await commands.unwatchCompany(c.id);
    if (r.status === 'ok') await load();
    else error = r.error;
  }
</script>

<header class="head"><span class="label">Companies</span></header>
<p class="note lede">Job types say what you want. Companies say where to look. CeeVee reads the job board of every company you watch on each search, sorts what it finds against your job types, and marks jobs from these companies Watching. You can also tell CeeVee in chat, such as "watch Stripe and Figma".</p>

<section class="form" aria-label="Watch a company">
  <label>Company name or careers link<input placeholder="For example Stripe, or jobs.lever.co/acme" bind:value={name} onkeydown={(e) => e.key === 'Enter' && name.trim() && add()} /></label>
  {#if name.trim() && !isLink(name)}
    <label>Careers link, if CeeVee cannot find it by name (optional)<input placeholder="https://" bind:value={link} /></label>
  {/if}
  <div class="row"><button onclick={add} disabled={busy || name.trim() === ''}>{busy ? 'Looking for its job board…' : 'Watch company'}</button></div>
</section>
{#if message}<p role="status">{message}</p>{/if}
{#if error}<p role="alert">{error}</p>{/if}

{#if loaded && !error && items.length === 0}
  <EmptyState title="No companies yet">
    <p>Add the companies you would like to work for. CeeVee finds their job boards and checks them on every search. Companies you keep from email appear here too.</p>
  </EmptyState>
{:else if items.length > 0}
  <ul class="list" aria-label="Watched companies">
    {#each items as c (c.id)}
      <li>
        <div class="text">
          <b>{c.name}</b>
          <span class="note">{boardLine(c)}</span>
        </div>
        <button class="ghost" onclick={() => stop(c)}>Stop watching</button>
      </li>
    {/each}
  </ul>
{/if}

<header class="head"><span class="label">Job boards</span></header>
<p class="note lede">These are the kinds of job boards CeeVee can read. Add a company by name or paste its careers link and CeeVee works out which board it uses. For any other job site, such as Indeed or LinkedIn, use Add a job board below.</p>
<AddBoard onchange={load} />
<ul class="list" aria-label="Job boards">
  {#each boardSystems as b (b.name)}
    <li class:off={!b.ready}>
      <div class="text"><b>{b.name}</b><span class="note">{b.note}</span></div>
      <span class="note">{b.ready ? 'On' : 'Not yet'}</span>
    </li>
  {/each}
  <li class="starter"><StarterToggle /></li>
</ul>

<style>
  .head { display: flex; align-items: center; justify-content: space-between; margin-top: 8px; }
  .lede { max-width: 60ch; margin: 0; }
  .list { list-style: none; margin: 0; padding: 0; border: 1px solid var(--line); border-radius: var(--r-md); background: var(--surface); }
  .list li { display: flex; align-items: center; justify-content: space-between; gap: 16px; padding: 8px 12px; border-bottom: 1px solid var(--line); }
  .list li:last-child { border-bottom: 0; }
  .list li.off .text { opacity: 0.6; }
  .text { display: flex; flex-direction: column; gap: 2px; min-width: 0; }
  b { color: var(--ink); font-weight: 500; }
  .form { display: flex; flex-direction: column; gap: 8px; max-width: 520px; padding: 12px; border: 1px solid var(--line); border-radius: var(--r-md); background: var(--surface); }
  .form label { display: flex; flex-direction: column; gap: 4px; font-size: 12px; color: var(--muted); }
  .row { display: flex; gap: 8px; }
</style>
