<script lang="ts">
  import { onMount } from 'svelte';
  import { commands, type CompanyLine } from '$lib/bindings';
  import { addedMessage, boardLine, captureNote, captureSupported, boardSystems, isLink, needsLookup } from '$lib/companies';
  import FormChat from '$lib/components/FormChat.svelte';
  import type { FormUpdate } from '$lib/formchat';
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
  let looking = $state(false);
  let pasteFor = $state<number | null>(null);
  let pasted = $state('');
  let fixing = $state<number | null>(null);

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

  /** Look for the job boards of companies that have none, such as ones kept from email. */
  async function lookUp() {
    if (looking || !needsLookup(items)) return;
    looking = true;
    try {
      const r = await commands.findCompanyBoards();
      if (r.status === 'ok') items = r.data;
    } finally {
      looking = false;
    }
  }
  onMount(async () => {
    await load();
    await lookUp();
  });

  async function useLink(c: CompanyLine) {
    const l = pasted.trim();
    if (!l) return;
    error = message = '';
    fixing = c.id;
    const r = await commands.addCompany(c.name, l);
    fixing = null;
    if (r.status !== 'ok') {
      error = r.error;
      return;
    }
    message = addedMessage(r.data);
    if (r.data.board) pasteFor = null;
    pasted = '';
    await load();
  }

  function fromChat(u: FormUpdate) {
    if (typeof u.values.name === 'string') name = u.values.name;
    if (typeof u.values.link === 'string') link = u.values.link;
  }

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

<div class="pair">
<section class="form" aria-label="Watch a company">
  <label>Company name or careers link<input placeholder="For example Stripe, or jobs.lever.co/acme" bind:value={name} onkeydown={(e) => e.key === 'Enter' && name.trim() && add()} /></label>
  {#if name.trim() && !isLink(name)}
    <label>Careers link, if CeeVee cannot find it by name (optional)<input placeholder="https://" bind:value={link} /></label>
  {/if}
  <div class="row"><button onclick={add} disabled={busy || name.trim() === ''} title={name.trim() === '' ? 'Type a company name first' : ''}>{busy ? 'Looking for its job board…' : 'Watch company'}</button></div>
</section>
<FormChat
  form="company"
  values={() => ({ name: name.trim(), link: link.trim() })}
  onfill={fromChat}
  intro="Tell me which company to watch, such as: watch Stripe, or paste a careers link. I fill in the form. Nothing is watched until you choose Watch company."
  placeholder="Name a company or paste its careers link"
  chips={['Watch Stripe', 'Watch Figma']}
  remember={false}
  compact />
</div>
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
          <span class="note">{looking && !c.board ? 'Looking for its job board…' : (captureNote(c) ?? boardLine(c))}</span>
          {#if !c.board && pasteFor === c.id}
            <form class="paste" onsubmit={(e) => { e.preventDefault(); useLink(c); }}>
              <input aria-label="Careers link for {c.name}" placeholder="Careers page, such as https://acme.com/careers" bind:value={pasted} />
              <button disabled={fixing === c.id || pasted.trim() === ''} title={pasted.trim() === '' ? 'Paste a careers link first' : ''}>{fixing === c.id ? 'Checking…' : 'Use link'}</button>
              <button type="button" class="ghost" onclick={() => (pasteFor = null)}>Cancel</button>
            </form>
          {/if}
        </div>
        <div class="actions">
          {#if !c.board && c.capture_url && captureSupported(c)}
            <button onclick={() => commands.openPosting(c.capture_url!)}>Open careers page and capture with the extension</button>
          {/if}
          {#if !c.board && pasteFor !== c.id}
            <button class="ghost" onclick={() => { pasteFor = c.id; pasted = ''; }}>Paste careers link</button>
          {/if}
          <button class="ghost" onclick={() => stop(c)}>Stop watching</button>
        </div>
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
  .list { list-style: none; margin: 0; padding: 0; border: 0; box-shadow: var(--sheen), var(--elev-1); border-radius: 14px; background: var(--surface); }
  .list li { display: flex; align-items: center; justify-content: space-between; gap: 16px; padding: 8px 12px; border-bottom: 1px solid var(--line); }
  .list li:last-child { border-bottom: 0; }
  .list li.off .text { opacity: 0.6; }
  .text { display: flex; flex-direction: column; gap: 2px; min-width: 0; }
  b { color: var(--ink); font-weight: 500; }
  .pair { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); gap: 16px; align-items: start; }
  @media (max-width: 900px) { .pair { grid-template-columns: minmax(0, 1fr); } }
  .form { display: flex; flex-direction: column; gap: 8px; max-width: 520px; padding: 12px; border: 0; box-shadow: var(--sheen), var(--elev-1); border-radius: 14px; background: var(--surface); }
  .form label { display: flex; flex-direction: column; gap: 4px; font-size: 12px; color: var(--muted); }
  .row { display: flex; gap: 8px; }
  .actions { display: flex; gap: 4px; flex-shrink: 0; }
  .paste { display: flex; gap: 6px; margin-top: 4px; }
  .paste input { flex: 1; min-width: 200px; }
</style>
