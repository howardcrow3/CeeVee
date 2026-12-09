<script lang="ts">
  import { resolve } from '$app/paths';
  import { onMount } from 'svelte';
  import { commands, type ApplicationLine, type ProposalLine } from '$lib/bindings';
  import { applicationName, boardColumns, dropStatus, groupByStatus, importedText, interviewText, isDue, planText, starsText, statuses } from '$lib/applications';
  import { actionWords } from '$lib/approvals';
  import FormChat from '$lib/components/FormChat.svelte';
  import { applicationFormFrom, applicationValues, type FormUpdate } from '$lib/formchat';
  import { handoff, takeHandoff } from '$lib/formchat-handoff.svelte';
  import ChatLayout from '$lib/components/ChatLayout.svelte';
  import EmptyState from '$lib/components/EmptyState.svelte';

  let waiting = $state<ProposalLine[]>([]);
  let apps = $state<ApplicationLine[]>([]);
  let error = $state('');
  // eslint-disable-next-line no-undef
  let importFiles = $state<FileList | null>(null);
  let importResult = $state('');
  let importing = $state(false);

  async function calendar(id: number) {
    const r = await commands.interviewCalendarFile(id);
    if (r.status !== 'ok') {
      error = r.error;
      return;
    }
    // eslint-disable-next-line no-undef
    const url = URL.createObjectURL(new Blob([r.data], { type: 'text/calendar' }));
    const a = document.createElement('a');
    a.href = url;
    a.download = 'interview.ics';
    a.click();
    // eslint-disable-next-line no-undef
    URL.revokeObjectURL(url);
  }

  const today = new Date().toISOString().slice(0, 10);

  /** Save a change to an application's deadline, follow-up date or excitement. */
  async function plan(a: ApplicationLine, change: { deadline?: string; follow_up_on?: string; excitement?: number }) {
    error = '';
    const next = { deadline: a.deadline, follow_up_on: a.follow_up_on, excitement: a.excitement, ...change };
    const r = await commands.setApplicationPlan(a.id, next.deadline, next.follow_up_on, next.excitement);
    if (r.status !== 'ok') error = r.error;
    await load();
  }

  async function exportList() {
    error = '';
    const r = await commands.exportApplicationsCsv();
    if (r.status !== 'ok') {
      error = r.error;
      return;
    }
    // eslint-disable-next-line no-undef
    const url = URL.createObjectURL(new Blob([r.data], { type: 'text/csv' }));
    const a = document.createElement('a');
    a.href = url;
    a.download = 'ceevee-applications.csv';
    a.click();
    // eslint-disable-next-line no-undef
    URL.revokeObjectURL(url);
  }

  async function importList() {
    const file = importFiles?.[0];
    if (!file) return;
    importing = true;
    importResult = '';
    error = '';
    try {
      const r = await commands.importApplications(await file.text());
      if (r.status === 'ok') importResult = importedText(r.data);
      else error = r.error;
      await load();
    } catch (e) {
      error = `Could not read the file: ${String(e)}`;
    } finally {
      importing = false;
    }
  }

  async function load() {
    try {
      const r = await commands.listProposals();
      if (r.status === 'ok') waiting = r.data;
      else error = r.error;
      const a = await commands.listApplications();
      if (a.status === 'ok') apps = a.data;
      else error = a.error;
    } catch (e) {
      error = `Running outside the desktop app: ${String(e)}`;
    }
  }
  onMount(load);

  async function approve(id: number) {
    error = '';
    const r = await commands.approveProposal(id);
    if (r.status === 'ok') await load();
    else error = r.error;
  }

  async function skip(id: number) {
    const r = await commands.skipProposal(id);
    if (r.status === 'ok') await load();
    else error = r.error;
  }

  let view = $state<'board' | 'table'>('board');
  let expanded = $state<Set<string>>(new Set());
  const columns = $derived(boardColumns(apps, 5, expanded));
  function expand(key: string) {
    expanded = new Set([...expanded, key]);
  }

  let adding = $state(false);
  let company = $state('');
  let title = $state('');
  let status = $state('sent');

  /** Said in the main chat before coming here: opens the form and fills it from that message. */
  let start = $state('');
  let filled = $state<string[]>([]);
  // Also runs when the message arrives while this page is already open (chat pane beside it).
  $effect(() => {
    if (handoff.form !== 'application') return;
    const m = takeHandoff('application');
    if (m !== '') {
      start = m;
      adding = true;
    }
  });

  function fromChat(u: FormUpdate) {
    ({ company, title, status } = applicationFormFrom(u.values, { company, title, status }));
    filled = u.changed;
  }

  async function add() {
    error = '';
    const r = await commands.addApplication(company, title, status);
    if (r.status === 'ok') {
      company = '';
      title = '';
      adding = false;
      start = '';
      filled = [];
      await load();
    } else error = r.error;
  }

  let dragging = $state<ApplicationLine | null>(null);
  let over = $state<string | null>(null);

  function canDrop(key: string): boolean {
    return dragging != null && dropStatus(key, dragging.status) !== null;
  }

  async function drop(key: string) {
    const a = dragging;
    dragging = null;
    over = null;
    if (!a) return;
    const to = dropStatus(key, a.status);
    if (to) await move(a.id, to);
  }

  async function move(id: number, status: string) {
    error = '';
    const r = await commands.setApplicationStatus(id, status);
    await load();
    if (r.status !== 'ok') error = r.error;
  }
</script>
<ChatLayout>

<header class="head">
  <span class="label">Applications</span>
  <div class="tools">
    <div class="seg" role="group" aria-label="View">
      <button class:on={view === 'board'} aria-pressed={view === 'board'} onclick={() => (view = 'board')}>Board</button>
      <button class:on={view === 'table'} aria-pressed={view === 'table'} onclick={() => (view = 'table')}>Table</button>
    </div>
    <label class="button ghost" class:disabled={importing}>
      Import list
      <input type="file" accept=".csv,text/csv" bind:files={importFiles} onchange={importList} disabled={importing} hidden />
    </label>
    <button class="ghost" onclick={exportList} disabled={apps.length === 0}>Export CSV</button>
    <button onclick={() => (adding = !adding)}>{adding ? 'Cancel' : 'Add application'}</button>
  </div>
</header>
{#if error}<p role="alert">{error}</p>{/if}
{#if importResult}<p role="status">{importResult}</p>{/if}
{#if adding}
  <div class="pair">
    <form class="add" onsubmit={(e) => { e.preventDefault(); add(); }}>
      <label class:filled={filled.includes('company')}>Company <input bind:value={company} required oninput={() => (filled = filled.filter((k) => k !== 'company'))} /></label>
      <label class:filled={filled.includes('title')}>Job title <input bind:value={title} required oninput={() => (filled = filled.filter((k) => k !== 'title'))} /></label>
      <label class:filled={filled.includes('status')}>
        Status
        <select bind:value={status} onchange={() => (filled = filled.filter((k) => k !== 'status'))}>
          {#each statuses as st (st.value)}<option value={st.value}>{st.label}</option>{/each}
        </select>
      </label>
      <div class="row"><button type="submit">Add application</button></div>
    </form>
    <FormChat
      form="application"
      values={() => applicationValues({ company, title, status })}
      onfill={fromChat}
      intro="Tell me about it, such as: I applied to Acme as a product manager last week. I fill in the form. Nothing is added until you choose Add application."
      placeholder="Describe the application"
      {start} />
  </div>
{/if}
{#if waiting.length > 0}
  <section class="waiting" aria-label="Waiting on you">
    <h2>Waiting on you <span class="note">{waiting.length}</span></h2>
    <ul class="cards">
      {#each waiting as p (p.id)}
        <li>
          <b>{actionWords(p.action)}</b>
          {#if p.reason}<span class="note">{p.reason}</span>{/if}
          <div class="row">
            <button onclick={() => approve(p.id)}>Approve</button>
            <button class="ghost" onclick={() => skip(p.id)}>Skip</button>
          </div>
        </li>
      {/each}
    </ul>
  </section>
{/if}
{#if apps.length > 0 && view === 'board'}
  <div class="board">
    {#each columns as c (c.key)}
      <section
        class="col"
        class:over={over === c.key && canDrop(c.key)}
        aria-label={c.label}
        ondragover={(e) => { if (canDrop(c.key)) { e.preventDefault(); over = c.key; } }}
        ondragleave={() => { if (over === c.key) over = null; }}
        ondrop={(e) => { e.preventDefault(); drop(c.key); }}
      >
        <h2>{c.label} <span class="note">{c.total}</span></h2>
        <ul class="cards">
          {#each c.cards as a (a.id)}
            <li draggable="true" class:drag={dragging?.id === a.id} ondragstart={() => (dragging = a)} ondragend={() => { dragging = null; over = null; }}>
              <b>{a.title}</b>
              <span class="note">{a.company ?? 'Company not listed'}</span>
              {#if a.interview_at}<span class="note">{interviewText(a.interview_at)} · <button class="link" onclick={() => calendar(a.id)}>Add to calendar</button></span>{/if}
              {#if planText(a) || starsText(a.excitement)}<span class="note" class:due={isDue(a.follow_up_on, today)}>{planText(a)} {starsText(a.excitement)}</span>{/if}
              <select aria-label={`Status of ${applicationName(a)}`} value={a.status} onchange={(e) => move(a.id, e.currentTarget.value)}>
                {#each statuses as st (st.value)}<option value={st.value}>{st.label}</option>{/each}
              </select>
            </li>
          {/each}
        </ul>
        {#if c.more > 0}<button class="ghost more" onclick={() => expand(c.key)}>+{c.more} more</button>{/if}
      </section>
    {/each}
  </div>
{:else if apps.length > 0}
  {#each groupByStatus(apps) as g (g.status)}
    <section class="group">
      <h2>{statuses.find((x) => x.value === g.status)?.label} <span class="note">{g.items.length}</span></h2>
      <ul class="rows">
        {#each g.items as a (a.id)}
          <li>
            <b>{applicationName(a)}</b>
            {#if a.interview_at}<span class="note">{interviewText(a.interview_at)} · <button class="link" onclick={() => calendar(a.id)}>Add to calendar</button></span>{/if}
            <span class="plan">
              <label>Deadline <input type="date" value={a.deadline} onchange={(e) => plan(a, { deadline: e.currentTarget.value })} /></label>
              <label class:due={isDue(a.follow_up_on, today)}>Follow up <input type="date" value={a.follow_up_on} onchange={(e) => plan(a, { follow_up_on: e.currentTarget.value })} /></label>
              <select aria-label={`Excitement for ${applicationName(a)}`} value={a.excitement} onchange={(e) => plan(a, { excitement: Number(e.currentTarget.value) })}>
                <option value={0}>Excitement</option>
                {#each [1, 2, 3, 4, 5] as n (n)}<option value={n}>{starsText(n)}</option>{/each}
              </select>
            </span>
            <select aria-label="Status" value={a.status} onchange={(e) => move(a.id, e.currentTarget.value)}>
              {#each statuses as st (st.value)}<option value={st.value}>{st.label}</option>{/each}
            </select>
          </li>
        {/each}
      </ul>
    </section>
  {/each}
{/if}
{#if waiting.length === 0 && apps.length === 0 && !error && !adding}
  <EmptyState title="No applications yet"><p>Applications you start appear here with their status. Press Add application to track one you applied to elsewhere, or <a href={resolve('/inbox')}>sign in with Gmail</a> and CeeVee finds the ones already in your mail.</p></EmptyState>
{/if}
</ChatLayout>

<style>
  .head { display: flex; align-items: center; justify-content: space-between; }
  .tools { display: flex; gap: 8px; align-items: center; }
  .button { display: inline-block; }
  .pair { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); gap: 16px; align-items: start; }
  @media (max-width: 900px) { .pair { grid-template-columns: minmax(0, 1fr); } }
  .filled { box-shadow: -3px 0 0 var(--accent); padding-left: 6px; }
  .link { background: none; border: 0; padding: 0; height: auto; color: inherit; text-decoration: underline; cursor: pointer; font: inherit; }
  .disabled { opacity: 0.5; }
  .seg { display: inline-flex; border: 1px solid var(--line); border-radius: var(--r-sm); overflow: hidden; }
  .seg button { height: 26px; padding: 0 10px; border: 0; border-radius: 0; background: transparent; color: var(--body); font-size: 12.5px; }
  .seg button.on { background: var(--selected); color: var(--ink); }
  .seg button:hover:not(:disabled):not(.on) { background: var(--hover); }
  h2 { font-size: 13px; margin: 0 0 8px; display: flex; gap: 6px; align-items: baseline; }
  .board { display: grid; grid-template-columns: repeat(6, minmax(150px, 1fr)); gap: 8px; align-items: start; overflow-x: auto; }
  .col { background: var(--sidebar); border: 1px solid var(--line); border-radius: var(--r-md); padding: 8px; min-width: 0; }
  .cards, .rows { list-style: none; padding: 0; margin: 0; display: flex; flex-direction: column; gap: 6px; }
  .cards li { border: 1px solid var(--line); background: var(--surface); border-radius: var(--r-sm); padding: 8px; display: flex; flex-direction: column; gap: 4px; }
  .cards select { width: 100%; }
  .col.over { outline: 2px dashed var(--focus-ring); outline-offset: -2px; }
  .cards li[draggable='true'] { cursor: grab; }
  .cards li.drag { opacity: 0.5; }
  .more { width: 100%; margin-top: 6px; }
  .waiting { border: 1px solid var(--line); border-radius: var(--r-md); padding: 8px; background: var(--surface); }
  .waiting .cards { flex-direction: row; flex-wrap: wrap; }
  .waiting .cards li { min-width: 220px; flex: 1; }
  .group { max-width: 980px; }
  .plan { display: flex; gap: 8px; align-items: center; margin-left: auto; font-size: 12px; color: var(--muted); }
  .plan label { display: flex; gap: 4px; align-items: center; }
  .due { color: var(--accent); font-weight: 500; }
  .rows li { display: flex; justify-content: space-between; align-items: center; gap: 12px; border-bottom: 1px solid var(--line); min-height: 30px; }
  b { color: var(--ink); font-weight: 500; }
  .row { display: flex; gap: 8px; }
  .add { max-width: 480px; display: flex; flex-direction: column; gap: 8px; border: 1px solid var(--line); border-radius: var(--r-md); background: var(--surface); padding: 12px; }
  .add label { display: flex; flex-direction: column; gap: 4px; font-size: 12px; color: var(--muted); }
</style>
