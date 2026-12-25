<script lang="ts">
  import { plainError } from '$lib/errors';
  import { resolve } from '$app/paths';
  import { onDestroy, onMount } from 'svelte';
  import { commands, type SheetAdded, type SheetCompany, type SheetView, type SheetWatched } from '$lib/bindings';
  import ChatLayout from '$lib/components/ChatLayout.svelte';
  import EmptyState from '$lib/components/EmptyState.svelte';
  import { downloads } from '$lib/downloads.svelte';
  import { flyToDownloads } from '$lib/turtlebox/tb-fly.js';
  import { SHEET_ACCEPT, addLabel, canPick, columnName, defaultPicked, fileProblem, progressMeta, statusWord, toggle, toneOf, watchLabel, whyNotPick } from '$lib/sheet';

  const CHECK_ID = 'sheet-check';
  let view = $state<SheetView | null>(null);
  let loaded = $state(false);
  let error = $state('');
  let opening = $state(false);
  let picked = $state<Set<number>>(new Set());
  let added = $state<SheetAdded | null>(null);
  let adding = $state(false);
  let companies = $state<SheetCompany[]>([]);
  let toWatch = $state<Set<string>>(new Set());
  let watching = $state(false);
  let watched = $state<SheetWatched[] | null>(null);
  let timer: number | undefined;
  let wasRunning = false;
  let fileInput: HTMLInputElement | undefined = $state();

  /** Keep the Downloads panel in step with the link check. */
  function publish(v: SheetView | null) {
    if (!v || (!v.running && !wasRunning)) return;
    const state = v.running ? 'running' : v.checked ? 'done' : 'canceled';
    downloads.update({
      id: CHECK_ID, name: 'Checking job links', note: v.name, total: v.total, done: v.running ? v.done : v.total, state,
      // The panel shows this line in place of a size and speed.
      ...({ meta: v.running ? progressMeta(v.done, v.total) : v.checked ? 'Done' : 'Stopped' } as object),
      actions: { cancel: () => void cancel() }
    });
  }

  async function refresh() {
    const r = await commands.sheetView();
    if (r.status !== 'ok') return;
    const was = wasRunning;
    view = r.data;
    publish(r.data);
    wasRunning = !!r.data?.running;
    if (was && !wasRunning) {
      stopPolling();
      if (r.data?.checked) {
        picked = defaultPicked(r.data.jobs);
        await loadCompanies();
      }
    }
  }

  function poll() {
    if (timer === undefined) timer = window.setInterval(() => void refresh(), 800);
  }
  function stopPolling() {
    if (timer !== undefined) window.clearInterval(timer);
    timer = undefined;
  }

  async function loadCompanies() {
    const r = await commands.sheetCompanies();
    if (r.status === 'ok') {
      companies = r.data;
      toWatch = new Set(r.data.filter((c) => !c.watched).map((c) => c.name));
    }
  }

  onMount(async () => {
    try {
      await refresh();
      if (view?.running) {
        wasRunning = true;
        poll();
      } else if (view?.checked) {
        picked = defaultPicked(view.jobs);
        await loadCompanies();
      }
    } catch (e) {
      error = `Running outside the desktop app: ${String(e)}`;
    } finally {
      loaded = true;
    }
  });
  onDestroy(stopPolling);

  async function onFile(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = '';
    if (!file) return;
    await openFile(file);
  }

  async function openFile(file: File) {
    error = '';
    added = watched = null;
    const problem = fileProblem(file.name, file.size);
    if (problem) {
      error = problem;
      return;
    }
    opening = true;
    try {
      const bytes = Array.from(new Uint8Array(await file.arrayBuffer()));
      const r = await commands.sheetOpen(file.name, bytes);
      if (r.status !== 'ok') {
        error = plainError(r.error).text;
        return;
      }
      view = r.data;
      picked = new Set();
      companies = [];
      if (r.data.columns_ok && r.data.jobs.length > 0) await check();
    } finally {
      opening = false;
    }
  }

  function onDrop(e: DragEvent) {
    e.preventDefault();
    const f = e.dataTransfer?.files?.[0];
    if (f) void openFile(f);
  }

  async function check() {
    error = '';
    const r = await commands.sheetCheck();
    if (r.status !== 'ok') {
      error = plainError(r.error).text;
      return;
    }
    flyToDownloads(fileInput ?? null);
    wasRunning = true;
    await refresh();
    poll();
  }

  async function cancel() {
    await commands.sheetCancel();
  }

  async function add() {
    if (!view || picked.size === 0) return;
    adding = true;
    error = '';
    try {
      const r = await commands.sheetAdd([...picked]);
      if (r.status === 'ok') {
        added = r.data;
        await refresh();
        picked = new Set();
      } else error = plainError(r.error).text;
    } finally {
      adding = false;
    }
  }

  async function watch() {
    if (toWatch.size === 0) return;
    watching = true;
    error = '';
    try {
      const r = await commands.sheetWatch([...toWatch]);
      if (r.status === 'ok') {
        watched = r.data;
        await loadCompanies();
      } else error = plainError(r.error).text;
    } finally {
      watching = false;
    }
  }

  async function close() {
    await commands.sheetClose();
    downloads.remove(CHECK_ID);
    view = null;
    companies = [];
    watched = null;
    added = null;
    picked = new Set();
  }

  // Which columns to use when CeeVee guessed wrong.
  let cols = $state({ company: -1, title: -1, location: -1, url: -1 });
  $effect(() => {
    if (view) cols = { company: view.columns.company ?? -1, title: view.columns.title ?? -1, location: view.columns.location ?? -1, url: view.columns.url ?? -1 };
  });
  async function applyColumns() {
    if (!view || cols.company < 0 || cols.title < 0) return;
    const n = (v: number) => (v < 0 ? null : v);
    const r = await commands.sheetSetColumns({ ...view.columns, company: cols.company, title: cols.title, location: n(cols.location), url: n(cols.url) });
    if (r.status === 'ok') {
      view = r.data;
      if (r.data.columns_ok && r.data.jobs.length > 0) await check();
    } else error = plainError(r.error).text;
  }

  const running = $derived(view?.running ?? false);
  const waiting = $derived(view ? view.jobs.filter((j) => j.status === 'waiting').length : 0);
  const pickable = $derived(view ? view.jobs.filter(canPick) : []);
  const allPicked = $derived(pickable.length > 0 && pickable.every((j) => picked.has(j.index)));
  function pickAll() {
    picked = allPicked ? new Set() : new Set(pickable.map((j) => j.index));
  }
</script>

<ChatLayout focus="the spreadsheet of jobs being imported">
{#snippet bar()}
  <span class="label">Import jobs</span>
  <span class="spacer"></span>
  <a class="btn" href={resolve('/jobs')}>Back to Jobs</a>
{/snippet}

<p class="note lede">Job sites let you export a list of openings as a spreadsheet. Choose that file and CeeVee checks that each link still works, finds the posting again on the company's own job board when a link is dead, skips what you already have, and adds the rest to Jobs. You can also watch the companies in it.</p>

<input bind:this={fileInput} class="file" type="file" accept={SHEET_ACCEPT} aria-label="Choose a spreadsheet of jobs" onchange={onFile} />
{#if !view}
  <section class="drop" aria-label="Open a job list" ondragover={(e) => e.preventDefault()} ondrop={onDrop}>
    <p>Drop a spreadsheet here (.xlsx or .csv), or</p>
    <button disabled={opening} aria-busy={opening} onclick={() => fileInput?.click()}>{opening ? 'Reading the file…' : 'Choose a file'}</button>
  </section>
{:else}
  <section class="top" aria-label="This file">
    <b>{view.name}</b>
    <span class="note" role="status">{view.summary}</span>
    <span class="spacer"></span>
    {#if running}
      <button class="ghost" onclick={cancel}>Stop checking</button>
    {:else}
      <button class="ghost" onclick={close}>Choose another file</button>
    {/if}
  </section>
  {#if running}
    <div class="tb-progress" role="progressbar" aria-label="Checking links" aria-valuemin="0" aria-valuemax="100" aria-valuenow={view.total ? Math.floor((view.done / view.total) * 100) : 0} style="--v:{view.total ? view.done / view.total : 0}"><i></i></div>
    <p class="note" role="status">{progressMeta(view.done, view.total)}. You can keep using CeeVee; progress is also in Downloads.</p>
  {/if}
  {#if !view.columns_ok || view.jobs.length === 0}
    <section class="form" aria-label="Which column is which">
      <p>{view.jobs.length === 0 && view.columns_ok ? 'No jobs were found under those columns.' : 'CeeVee could not tell which column is the company and which is the job title.'} Choose them.</p>
      {#each [['company', 'Company'], ['title', 'Job title'], ['location', 'Location (optional)'], ['url', 'Link (optional)']] as [key, label] (key)}
        <label>{label}
          <select aria-label="{label} column" value={cols[key as keyof typeof cols]} onchange={(e) => (cols[key as keyof typeof cols] = Number(e.currentTarget.value))}>
            <option value={-1}>None</option>
            {#each view.headers as h, i (i)}<option value={i} title={h}>{columnName(view.headers, i)}</option>{/each}
          </select>
        </label>
      {/each}
      <div class="row"><button disabled={cols.company < 0 || cols.title < 0} title={cols.company < 0 || cols.title < 0 ? 'Choose the company and job title columns' : ''} onclick={applyColumns}>Use these columns</button></div>
    </section>
  {/if}
  {#if view.jobs.length > 0}
    {#if !running && !view.checked}
      <div class="row"><button onclick={check}>Check the links</button></div>
    {/if}
    <div class="plate">
      <table aria-label="Jobs in the file">
        <thead><tr>
          <th class="pick"><input type="checkbox" aria-label="Tick every job that can be added" checked={allPicked} disabled={pickable.length === 0} title={pickable.length === 0 ? 'Nothing can be ticked until the check finishes' : ''} onchange={pickAll} /></th>
          <th>Company</th><th>Job</th><th>Place</th><th>Link</th>
        </tr></thead>
        <tbody>
          {#each view.jobs as j (j.index)}
            <tr class:dim={j.known}>
              <td class="pick"><input type="checkbox" aria-label="Add {j.title} at {j.company}" checked={picked.has(j.index)} disabled={!canPick(j)} title={whyNotPick(j)} onchange={() => (picked = toggle(picked, j.index))} /></td>
              <td>{j.company}</td>
              <td class="t" title={j.title}>{j.title}</td>
              <td>{j.location || '–'}</td>
              <td>
                {#if j.known}<span class="chip idle">Already in CeeVee</span>
                {:else}<span class="chip {toneOf(j.status)}" title={j.note}>{statusWord(j.status)}</span>{/if}
                {#if j.status === 'repaired'}<span class="note small">{j.note}</span>{/if}
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
    <div class="row">
      <button disabled={adding || picked.size === 0 || running} aria-busy={adding} title={picked.size === 0 ? 'Tick the jobs to add' : running ? 'Wait for the check to finish' : ''} onclick={add}>{adding ? 'Adding…' : addLabel(picked.size)}</button>
      {#if waiting > 0 && !running}<span class="note">{waiting} not checked yet.</span>{/if}
    </div>
    {#if added}<p role="status">{added.message} <a href={resolve('/jobs')}>See them in Jobs</a></p>{/if}
  {/if}

  {#if companies.length > 0}
    <section class="form" aria-label="Companies in this file">
      <b>Companies in this file</b>
      <p class="note">Watch a company and CeeVee reads its job board on every search, so you hear about new jobs there too.</p>
      <ul class="list">
        {#each companies as c (c.name)}
          <li>
            <label><input type="checkbox" disabled={c.watched} title={c.watched ? 'Already watched' : ''} checked={c.watched || toWatch.has(c.name)} onchange={() => (toWatch = toggle(toWatch, c.name))} /> <b>{c.name}</b> <span class="note">{c.jobs} {c.jobs === 1 ? 'job' : 'jobs'}{c.watched ? ' · already watched' : ''}</span></label>
            {#if c.about}<span class="note small">{c.about}</span>{/if}
          </li>
        {/each}
      </ul>
      <div class="row"><button disabled={watching || toWatch.size === 0} aria-busy={watching} title={toWatch.size === 0 ? 'Tick the companies to watch' : ''} onclick={watch}>{watching ? 'Finding job boards…' : watchLabel(toWatch.size)}</button></div>
      {#if watched}
        <p role="status">Watching {watched.length} {watched.length === 1 ? 'company' : 'companies'}. {watched.filter((w) => w.board).length} job boards found.{watched.some((w) => !w.board) ? ' The rest can be fixed on the Companies page.' : ''} <a href={resolve('/companies')}>Open Companies</a></p>
      {/if}
    </section>
  {/if}
{/if}
{#if error}<p role="alert">{error}</p>{/if}
{#if loaded && !view && !error}
  <EmptyState title="Nothing opened yet">
    <p>Export your list of jobs from the site as a .xlsx or .csv file and choose it above. Nothing is added until you press Add.</p>
  </EmptyState>
{/if}
</ChatLayout>


<style>
  .spacer { flex: 1; }
  .file { display: none; }
  .lede { max-width: 760px; }
  .btn { display: inline-flex; align-items: center; height: 26px; padding: 0 10px; border: 0; box-shadow: var(--sheen), var(--elev-1); border-radius: 10px; color: var(--ink); text-decoration: none; font-size: 12.5px; white-space: nowrap; }
  .drop { border: 1px dashed var(--border-control); border-radius: 14px; padding: 32px; display: flex; flex-direction: column; align-items: center; gap: 12px; background: var(--surface); }
  .top { display: flex; align-items: center; gap: 12px; flex-wrap: wrap; }
  .form { display: flex; flex-direction: column; gap: 8px; max-width: 560px; }
  .form label { display: flex; flex-direction: column; gap: 4px; font-size: 12.5px; color: var(--muted); }
  .row { display: flex; gap: 8px; align-items: center; }
  .plate { border: 0; box-shadow: var(--sheen), var(--elev-1); border-radius: 14px; background: var(--surface); overflow-x: auto; }
  .plate td, .plate th { padding: 0 12px; height: 30px; vertical-align: middle; text-align: left; }
  .plate tr:last-child td { border-bottom: 0; }
  .t { max-width: 260px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .pick { width: 28px; padding-right: 0; }
  .dim { opacity: 0.6; }
  .chip { font-size: 11px; border: 0; box-shadow: var(--sheen), var(--elev-1); border-radius: var(--r-pill); padding: 0 6px; white-space: nowrap; }
  .chip.ok { color: var(--ok); }
  .chip.warn { color: var(--accent); }
  .chip.bad { color: var(--muted); text-decoration: line-through; }
  .small { font-size: 11.5px; display: block; }
  .list { list-style: none; padding: 0; margin: 0; display: flex; flex-direction: column; gap: 6px; }
  .list li { display: flex; flex-direction: column; }
  .list label { flex-direction: row; align-items: center; gap: 8px; color: var(--body); }
  b { color: var(--ink); font-weight: 500; }
</style>
