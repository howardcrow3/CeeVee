<script lang="ts">
  import { resolve } from '$app/paths';
  import { onMount } from 'svelte';
  import JobTypeSuggestions from '$lib/components/JobTypeSuggestions.svelte';
  import { commands, type CategoryLine, type JobDraft, type JobLine, type JobTypeMatch } from '$lib/bindings';
  import { startSummary, filterJobs, foundText, foundWithin, sortJobs, type FoundWindow, type JobSort, jobsOfType, draftLabel, draftNote, fitWord, placeCell, placeText, prepareSummary, selectedText, sourceText, sourcesSummary, statusLabel, statusOf, stepId, titleNeedsCheck, fitCell, OPEN_LIMIT, jobsCsv, companyNames, loadSeen, saveSeen, toggleAllIds, toggleId } from '$lib/jobs';
  import { searchSummary } from '$lib/boards';
  import FormChat from '$lib/components/FormChat.svelte';
  import { addJobFormFrom, addJobValues, type AddJobForm, type FormUpdate } from '$lib/formchat';
  import { handoff, takeHandoff } from '$lib/formchat-handoff.svelte';
  import { jobLinkIn } from '$lib/chat';
  import ChatLayout from '$lib/components/ChatLayout.svelte';
  import { jobFocus } from '$lib/chat';
  import ResumeReview from '$lib/components/ResumeReview.svelte';
  import ResumeGapPanel from '$lib/components/ResumeGapPanel.svelte';
  import PracticePanel from '$lib/components/PracticePanel.svelte';
  import IntroPanel from '$lib/components/IntroPanel.svelte';
  import EmptyState from '$lib/components/EmptyState.svelte';
  import { ai, loadAi } from '$lib/ai-ui.svelte';
  import { costNote } from '$lib/ai';

  let jobs = $state<JobLine[]>([]);
  let loaded = $state(false);
  let stateFilter = $state<'all' | 'new' | 'saved'>('all');
  let text = $state('');
  let openId = $state<number | null>(null);
  let types = $state<CategoryLine[]>([]);
  let matches = $state<JobTypeMatch[]>([]);
  let typeId = $state<number | null>(null);
  let foundWin = $state<FoundWindow>('any');
  let sortBy = $state<JobSort>('fit');
  // Jobs the person has opened; the rest show as New.
  let seen = $state<Set<number>>(new Set());
  function markSeen(id: number) {
    if (seen.has(id)) return;
    seen = new Set([...seen, id]);
    saveSeen(seen);
  }

  const shown = $derived(
    sortJobs(
      filterJobs(jobs, { state: stateFilter, text, only: jobsOfType(matches, typeId), seen }).filter((j) => foundWithin(j.found, foundWin)),
      sortBy
    )
  );
  const open = $derived(jobs.find((j) => j.id === openId) ?? null);
  const chips: { value: 'all' | 'new' | 'saved'; label: string }[] = [
    { value: 'all', label: 'All' },
    { value: 'new', label: 'New' },
    { value: 'saved', label: 'Saved' }
  ];
  let picked = $state<Set<number>>(new Set());
  $effect(() => {
    if (openId != null) markSeen(openId);
  });
  const allPicked = $derived(shown.length > 0 && shown.every((j) => picked.has(j.id)));

  function onRowKey(e: KeyboardEvent, id: number) {
    if (e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      openId = id;
    } else if (e.key === 'ArrowDown' || e.key === 'j' || e.key === 'ArrowUp' || e.key === 'k') {
      e.preventDefault();
      const next = stepId(shown.map((j) => j.id), id, e.key === 'ArrowDown' || e.key === 'j' ? 1 : -1);
      if (next != null) (document.querySelector(`[data-job="${next}"]`) as HTMLElement | null)?.focus();
    } else if (e.key === 'x') {
      e.preventDefault();
      picked = toggleId(picked, id);
    }
  }

  // Actions on one or many jobs. The bulk bar passes the ticked jobs, a row's "…" menu passes its own.
  let busy = $state(false);
  let started = $state(0);
  function clearFeedback() {
    summary = '';
    applyError = '';
    startNotes = [];
    draftMessage = '';
    started = 0;
  }
  let confirmDelete = $state<number[] | null>(null);
  const byId = (ids: number[]) => jobs.filter((j) => ids.includes(j.id));
  const plural = (n: number, one: string) => (n === 1 ? `1 ${one}` : `${n} ${one}s`);

  async function remove(ids: number[]) {
    confirmDelete = null;
    applyError = '';
    for (const id of ids) {
      const r = await commands.dismissJob(id);
      if (r.status !== 'ok') {
        applyError = r.error;
        break;
      }
    }
    picked = new Set();
    if (openId != null && ids.includes(openId)) openId = null;
    await load();
  }
  /** Delete: one job goes at once; several ask first, in the page (no pop-up dialog). */
  function askDelete(ids: number[]) {
    if (ids.length > 1) confirmDelete = ids;
    else remove(ids);
  }
  async function saveSel(ids: number[], saved: boolean) {
    applyError = '';
    const r = await commands.saveJobs(ids, saved);
    if (r.status !== 'ok') applyError = r.error;
    else summary = saved ? `Saved ${plural(ids.length, 'job')}.` : `Unsaved ${plural(ids.length, 'job')}.`;
    await load();
  }
  async function markApplied(ids: number[]) {
    applyError = '';
    for (const j of byId(ids)) {
      const r = await commands.addApplication(j.company ?? 'Company not listed', j.title, 'applied');
      if (r.status !== 'ok') {
        applyError = r.error;
        return;
      }
    }
    summary = `Marked ${plural(ids.length, 'job')} as applied. They are in Applications.`;
  }
  async function watchCompanies(ids: number[]) {
    applyError = '';
    const names = companyNames(byId(ids));
    if (names.length === 0) {
      applyError = 'These jobs do not list a company to watch.';
      return;
    }
    const r = await commands.sheetWatch(names);
    if (r.status !== 'ok') applyError = r.error;
    else summary = names.length === 1 ? 'Watching 1 company.' : `Watching ${names.length} companies.`;
    await load();
  }
  async function openMany(ids: number[]) {
    for (const j of byId(ids).slice(0, OPEN_LIMIT)) await openPosting(j.url);
    summary = ids.length > OPEN_LIMIT ? `Opened the first ${OPEN_LIMIT} of ${ids.length} postings.` : '';
  }
  function exportCsv(ids: number[]) {
    const blob = new globalThis.Blob([jobsCsv(byId(ids))], { type: 'text/csv' });
    const a = document.createElement('a');
    a.href = globalThis.URL.createObjectURL(blob);
    a.download = 'ceevee-jobs.csv';
    a.click();
    globalThis.URL.revokeObjectURL(a.href);
    summary = `Exported ${plural(ids.length, 'job')} to ceevee-jobs.csv.`;
  }
  /** Start applications one at a time: each writes a cover letter and resume and opens the form. */
  async function startMany(ids: number[]) {
    busy = true;
    clearFeedback();
    const lines: string[] = [];
    try {
      let n = 0;
      for (const j of byId(ids)) {
        preparing = j.id;
        const label = `${j.title}${j.company ? ` at ${j.company}` : ''}`;
        summary = `Starting ${ids.length === 1 ? 'the application' : `application ${n + 1} of ${ids.length}`} for ${label}. CeeVee is writing your cover letter and resume, then opening the form. This can take a minute.`;
        const s = await commands.startApplication(j.id);
        if (s.status !== 'ok') {
          lines.push(`${label}: could not start. ${s.error}`);
          applyError = s.error;
          continue;
        }
        n += 1;
        lines.push(...startSummary(s.data).map((t) => (ids.length === 1 ? t : `${label}: ${t}`)));
      }
      started = n;
      startNotes = lines;
      summary = n === 0 ? 'No application was started.' : `Started ${plural(n, 'application')}.`;
    } finally {
      preparing = null;
      busy = false;
    }
  }
  const everySaved = (ids: number[]) => byId(ids).length > 0 && byId(ids).every((j) => j.state === 'saved');
  type Act = 'start' | 'save' | 'applied' | 'watch' | 'open' | 'export' | 'delete';
  function act(kind: Act, ids: number[]) {
    if (ids.length === 0 || busy) return;
    if (kind === 'start') startMany(ids);
    else if (kind === 'save') saveSel(ids, !everySaved(ids));
    else if (kind === 'applied') markApplied(ids);
    else if (kind === 'watch') watchCompanies(ids);
    else if (kind === 'open') openMany(ids);
    else if (kind === 'export') exportCsv(ids);
    else askDelete(ids);
  }
  const acts: { kind: Act; label: (ids: number[]) => string; danger?: boolean }[] = [
    { kind: 'start', label: () => 'Start application' },
    { kind: 'save', label: (ids) => (everySaved(ids) ? 'Unsave' : 'Save') },
    { kind: 'applied', label: () => 'Mark applied' },
    { kind: 'watch', label: () => 'Watch company' },
    { kind: 'open', label: () => 'Open posting' },
    { kind: 'export', label: () => 'Export CSV' },
    { kind: 'delete', label: () => 'Delete', danger: true }
  ];

  /** Close any open row menu when a click lands outside it, or on Escape. */
  function closeMenus(e: MouseEvent) {
    const inside = (e.target as globalThis.Element | null)?.closest?.('details.menu');
    for (const d of document.querySelectorAll('details.menu[open]')) if (d !== inside) d.removeAttribute('open');
  }
  function menuKey(e: KeyboardEvent) {
    if (e.key === 'Escape') for (const d of document.querySelectorAll('details.menu[open]')) d.removeAttribute('open');
  }
  function pickMenu(e: Event, kind: Act, ids: number[]) {
    (e.currentTarget as HTMLElement).closest('details')?.removeAttribute('open');
    act(kind, ids);
  }
  let error = $state('');

  let searching = $state(false);
  let summary = $state('');
  /** How many jobs the one-time cleanup removed for fitting no job type. */
  let tidied = $state(0);
  let preparing = $state<number | null>(null);
  let applyError = $state('');

  async function prepare(id: number) {
    preparing = id;
    summary = '';
    applyError = '';
    try {
      const r = await commands.prepareApplication(id);
      if (r.status === 'ok') summary = prepareSummary(r.data);
      else applyError = r.error;
    } finally {
      preparing = null;
    }
  }

  let draft = $state<{ job: number; data: JobDraft } | null>(null);
  let drafting = $state<string | null>(null);
  let draftMessage = $state('');

  async function writeDraft(job: number, kind: string) {
    drafting = `${job}:${kind}`;
    draftMessage = '';
    applyError = '';
    try {
      const r = await commands.draftForJob(job, kind, '');
      if (r.status === 'ok') draft = { job, data: r.data };
      else applyError = r.error;
    } finally {
      drafting = null;
    }
  }

  async function saveDraft() {
    if (!draft) return;
    const r = await commands.saveJobDraft(draft.job, draft.data.kind, draft.data.content);
    if (r.status === 'ok') {
      draftMessage = `Saved the ${draftLabel(draft.data.kind)} in Documents.`;
      draft = null;
    } else applyError = r.error;
  }

  // Add a job from a link: read the page, let the person (or chat) correct it, keep it, and
  // optionally start the application.
  let adding = $state(false);
  let addForm = $state<AddJobForm>({ url: '', company: '', title: '', location: '', pay: '' });
  let addBody = $state('');
  let addStart = $state(true);
  let reading = $state(false);
  let savingJob = $state(false);
  let readNote = $state('');
  let addFilled = $state<string[]>([]);
  let startNotes = $state<string[]>([]);

  // A link said in the main chat arrives here and is read at once.
  $effect(() => {
    if (handoff.form !== 'add_job') return;
    const m = takeHandoff('add_job');
    if (m === '') return;
    adding = true;
    addForm.url = jobLinkIn(m) ?? m.trim();
    readLink();
  });

  function fromChat(u: FormUpdate) {
    const before = addForm.url;
    addForm = addJobFormFrom(u.values, addForm);
    addFilled = u.changed;
    if (addForm.url !== '' && addForm.url !== before && addForm.title === '' && addForm.company === '') readLink();
  }

  async function readLink() {
    const url = addForm.url.trim();
    if (url === '' || reading) return;
    reading = true;
    readNote = '';
    applyError = '';
    try {
      const r = await commands.readJobLink(url);
      if (r.status === 'ok') {
        addForm = { url: r.data.url, company: r.data.company, title: r.data.title, location: r.data.location, pay: r.data.pay };
        addBody = r.data.body;
        addFilled = ['url', 'company', 'title', 'location', 'pay'].filter((k) => addForm[k as keyof AddJobForm] !== '');
        readNote = r.data.read_by === 'ai' ? 'The local AI read the posting. Check the details.' : 'Read from the posting. Check the details.';
      } else applyError = r.error;
    } finally {
      reading = false;
    }
  }

  async function addJob() {
    if (savingJob) return;
    savingJob = true;
    applyError = '';
    startNotes = [];
    summary = '';
    try {
      const f = addForm;
      const r = await commands.addJob(f.url.trim(), f.title, f.company, f.location, f.pay, addBody);
      if (r.status !== 'ok') {
        applyError = r.error;
        return;
      }
      const id = r.data.id;
      const label = `${f.title} at ${f.company}`;
      summary = r.data.duplicate ? `${label} was already in your list.` : `Added ${label}.`;
      adding = false;
      addForm = { url: '', company: '', title: '', location: '', pay: '' };
      addBody = '';
      readNote = '';
      addFilled = [];
      await load();
      openId = id;
      if (addStart) {
        preparing = id;
        summary += ' Writing your cover letter and resume, then opening the form…';
        const s = await commands.startApplication(id);
        if (s.status === 'ok') {
          startNotes = startSummary(s.data);
          summary = r.data.duplicate ? `${label} was already in your list.` : `Added ${label}.`;
        } else applyError = s.error;
        preparing = null;
      }
    } finally {
      savingJob = false;
    }
  }

  async function openPosting(url: string) {
    const r = await commands.openPosting(url);
    if (r.status !== 'ok') applyError = r.error;
  }

  /** Jobs have to fit a job type. Once, remove older board jobs that fit none, and say how many. */
  async function tidy() {
    try {
      const r = await commands.tidyJobs();
      if (r.status === 'ok') tidied = r.data;
    } catch {
      /* outside the desktop app */
    }
  }

  async function load() {
    try {
      const r = await commands.listJobs();
      if (r.status === 'ok') jobs = r.data;
      else error = r.error;
      const [t, m] = await Promise.all([commands.listCategories(), commands.listJobTypeMatches()]);
      if (t.status === 'ok') types = t.data;
      if (m.status === 'ok') matches = m.data;
    } catch (e) {
      error = `Running outside the desktop app: ${String(e)}`;
    } finally {
      loaded = true;
    }
  }
  /** Quietly fix weak titles from the job links and score fit; reload when something changed. */
  async function refreshFound() {
    try {
      const r = await commands.refreshFoundJobs();
      if (r.status === 'ok' && r.data > 0) await load();
    } catch {
      /* outside the desktop app, or offline: the list stays as it is */
    }
  }
  onMount(() => {
    seen = loadSeen();
    tidy().then(load).then(refreshFound);
    loadAi();
  });

  /** Before a big cloud request, its cost: "Uses about 40 Turtle AI cloud credits." */
  let writingCost = $derived(
    [
      costNote(ai.view?.settings ?? null, ai.view?.features.find((f) => f.feature === 'cover_letter')),
      costNote(ai.view?.settings ?? null, ai.view?.features.find((f) => f.feature === 'tailor'))
    ].find((n) => n) ?? ''
  );

  async function search() {
    searching = true;
    summary = '';
    const r = await commands.runSearch();
    if (r.status === 'ok') {
      summary = searchSummary(r.data);
      await load();
    } else error = r.error;
    searching = false;
  }
</script>
<svelte:window onclick={closeMenus} onkeydown={menuKey} />
{#snippet menu(j: JobLine)}
  <details class="menu">
    <summary aria-label={`More for ${j.title}`}>⋯</summary>
    <div class="pop" role="menu">
      {#each acts as a (a.kind)}
        {#if a.kind === 'delete'}<hr />{/if}
        <button class="ghost" class:danger={a.danger} role="menuitem" disabled={busy} title={busy ? 'Wait for the current action to finish.' : undefined} onclick={(e) => pickMenu(e, a.kind, [j.id])}>{a.label([j.id])}</button>
      {/each}
    </div>
  </details>
{/snippet}
<ChatLayout focus={open ? jobFocus(open) : ''}>
{#snippet bar()}
  <span class="label">Jobs</span>
  <span class="spacer"></span>
  <button onclick={search} disabled={searching || (loaded && types.length === 0)} aria-busy={searching} title={loaded && types.length === 0 ? 'Add a job type first' : ''}>{searching ? 'Searching…' : 'Search now'}</button>
  <button class="ghost" onclick={() => (adding = !adding)}>{adding ? 'Cancel' : 'Add job'}</button>
  <a class="btn" href={resolve('/jobs/import')}>Import spreadsheet</a>
{/snippet}

{#if tidied > 0}
  <p class="note" role="status">Removed {tidied} {tidied === 1 ? 'job' : 'jobs'} that did not fit any of your job types. Jobs only show up when they fit a job type.</p>
{/if}
{#if loaded && !error && (jobs.length === 0 || !types.some((t) => t.active))}
  <JobTypeSuggestions onadded={load} />
{/if}
{#if loaded && types.length === 0 && jobs.length > 0}
  <div class="bulk" role="region" aria-label="Where these jobs came from">
    <span>{sourcesSummary(jobs)}. CeeVee only searches for what you ask for, so add a job type to start finding more.</span>
    <a class="btn" href={resolve('/job-types')}>Add a job type</a>
  </div>
{/if}
{#if adding}
  <div class="pair">
    <form class="add" onsubmit={(e) => { e.preventDefault(); addJob(); }}>
      <label class:filled={addFilled.includes('url')}>Link to the job posting
        <span class="row">
          <input type="url" placeholder="https://" bind:value={addForm.url} required oninput={() => (addFilled = addFilled.filter((k) => k !== 'url'))} onkeydown={(e) => { if (e.key === 'Enter') { e.preventDefault(); readLink(); } }} />
          <button type="button" class="ghost" disabled={reading || addForm.url.trim() === ''} title={addForm.url.trim() === '' ? 'Paste a link first' : ''} aria-busy={reading} onclick={readLink}>{reading ? 'Reading…' : 'Read link'}</button>
        </span>
      </label>
      {#if readNote}<p class="note" role="status">{readNote}</p>{/if}
      <label class:filled={addFilled.includes('company')}>Company <input bind:value={addForm.company} required oninput={() => (addFilled = addFilled.filter((k) => k !== 'company'))} /></label>
      <label class:filled={addFilled.includes('title')}>Job title <input bind:value={addForm.title} required oninput={() => (addFilled = addFilled.filter((k) => k !== 'title'))} /></label>
      <label class:filled={addFilled.includes('location')}>Place <input bind:value={addForm.location} oninput={() => (addFilled = addFilled.filter((k) => k !== 'location'))} /></label>
      <label class:filled={addFilled.includes('pay')}>Pay <input bind:value={addForm.pay} oninput={() => (addFilled = addFilled.filter((k) => k !== 'pay'))} /></label>
      <label class="startcheck"><input type="checkbox" bind:checked={addStart} /> Start the application: write a cover letter and tailored resume, then fill in the form for you to check</label>
      <div class="row"><button type="submit" disabled={savingJob || reading} aria-busy={savingJob}>{savingJob ? 'Adding…' : addStart ? 'Add job and apply' : 'Add job'}</button></div>
    </form>
    <FormChat
      form="add_job"
      values={() => addJobValues(addForm)}
      onfill={fromChat}
      intro="Paste a link to a job and I read the posting and fill in the form. You can correct anything here or by telling me. Nothing is added until you choose Add job."
      placeholder="Paste a link or describe the job"
      chips={['Paste a job link']}
      remember={false} />
  </div>
{/if}
{#if startNotes.length > 0 || summary || applyError || draftMessage}
  <!-- Pinned to the window so the result of an action is seen however far down the list the person is. -->
  <div class="toast" aria-busy={busy}>
    <div class="thead"><b>{busy ? 'Working…' : applyError ? 'That did not work' : 'Done'}</b><button class="ghost" aria-label="Dismiss message" onclick={clearFeedback}>Close</button></div>
    {#if summary}<p role="status">{summary}</p>{/if}
    {#if startNotes.length > 0}<ul class="notes" role="status">{#each startNotes as n, i (i)}<li>{n}</li>{/each}</ul>{/if}
    {#if draftMessage}<p role="status">{draftMessage}</p>{/if}
    {#if applyError}<p role="alert">{applyError}</p>{/if}
    {#if started > 0 && !busy}<p class="note">Next: read the drafts in Documents, check the form that opened, then press Submit yourself. <a href={resolve('/applications')}>See it in Applications</a></p>{/if}
  </div>
{/if}
{#if draft && draft.data.kind === 'tailored_resume' && draft.data.before !== ''}
  <ResumeReview before={draft.data.before} after={draft.data.after} flagged={draft.data.flagged} bind:content={draft.data.content} onaccept={saveDraft} onthrow={() => (draft = null)} />
{:else if draft}
  <section class="draft">
    <h2>Your {draftLabel(draft.data.kind)}</h2>
    <p class="note">{draftNote(draft.data.flagged)}</p>
    <textarea aria-label="Draft" rows="14" bind:value={draft.data.content}></textarea>
    <div class="row">
      <button onclick={saveDraft}>Save to Documents</button>
      <button class="ghost" onclick={() => (draft = null)}>Throw away</button>
    </div>
  </section>
{/if}
{#if error}
  <p role="alert">{error}</p>
{:else if loaded && jobs.length === 0}
  <EmptyState title="Jobs CeeVee finds will appear here">
    <p>Jobs only show up when they fit one of your <a href={resolve('/job-types')}>job types</a>. Tell CeeVee in chat what job you want, or add one of the suggestions above. Each job shows where it was found.</p>
  </EmptyState>
{:else if jobs.length > 0}
  <div class="bar">
    <div class="seg" role="group" aria-label="Status">
      {#each chips as c (c.value)}
        <button class:on={stateFilter === c.value} aria-pressed={stateFilter === c.value} onclick={() => (stateFilter = c.value)}>{c.label}</button>
      {/each}
    </div>
    {#if types.length > 0}
      <select aria-label="Job type" value={typeId ?? ''} onchange={(e) => (typeId = e.currentTarget.value === '' ? null : Number(e.currentTarget.value))}>
        <option value="">All job types</option>
        {#each types as t (t.id)}<option value={t.id}>{t.name}</option>{/each}
      </select>
    {/if}
    <select aria-label="Found" bind:value={foundWin}>
      <option value="any">Found any time</option>
      <option value="today">Found today</option>
      <option value="week">Found in the past 7 days</option>
      <option value="month">Found in the past 30 days</option>
    </select>
    <select aria-label="Sort jobs" bind:value={sortBy}>
      <option value="fit">Best fit first</option>
      <option value="newest">Newest found first</option>
      <option value="oldest">Oldest found first</option>
    </select>
    <input class="find" aria-label="Filter jobs" placeholder="Filter by title, company or place" bind:value={text} />
    <span class="count note">{shown.length} of {jobs.length}</span>
  </div>
  {#if picked.size > 0}
    <div class="bulk" role="region" aria-label="Selected jobs">
      <b>{selectedText(picked.size)}</b>
      {#each acts.filter((a) => a.kind !== 'delete') as a (a.kind)}
        <button class="ghost" disabled={busy} title={busy ? 'Wait for the current action to finish.' : undefined} onclick={() => act(a.kind, [...picked])}>{a.label([...picked])}{a.kind === 'open' && picked.size > 1 ? 's' : ''}</button>
      {/each}
      <button class="ghost danger" disabled={busy} title={busy ? 'Wait for the current action to finish.' : undefined} onclick={() => act('delete', [...picked])}>Delete selected</button>
      <button class="ghost" onclick={() => (picked = new Set())}>Deselect all</button>
    </div>
    {#if confirmDelete}
      <div class="bulk" role="alertdialog" aria-label="Confirm delete">
        <b>Delete {plural(confirmDelete.length, 'job')}? They leave your list and are not found again.</b>
        <button class="ghost danger" onclick={() => remove(confirmDelete ?? [])}>Yes, delete</button>
        <button class="ghost" onclick={() => (confirmDelete = null)}>Keep them</button>
      </div>
    {/if}
  {/if}
  <div class="split" class:with-detail={open}>
    <div class="plate">
      <table>
        <thead>
          <tr><th class="pick"><input type="checkbox" aria-label="Select all shown" checked={allPicked} onchange={() => (picked = toggleAllIds(picked, shown.map((j) => j.id)))} /></th><th>Role</th><th>Company</th><th>Place</th><th>Status</th><th>Fit</th><th>Source</th><th class="pick"><span class="sr">Actions</span></th></tr>
        </thead>
        <tbody>
          {#each shown as j (j.id)}
            <tr class="jr" class:sel={openId === j.id} data-job={j.id} tabindex="0" onclick={() => (openId = j.id)} onkeydown={(e) => onRowKey(e, j.id)}>
              <td class="pick" onclick={(e) => e.stopPropagation()}><input type="checkbox" aria-label={`Select ${j.title}`} checked={picked.has(j.id)} onchange={() => (picked = toggleId(picked, j.id))} /></td>
              <td class="t"><b>{j.title}</b>{#if titleNeedsCheck(j.title, j.company)} <span class="check" title="This title may be wrong. Open the posting to check it.">Check</span>{/if}</td>
              <td class="t">{j.company ?? 'Company not listed'}{#if j.watching} <span class="eye" title="You are watching this company" aria-label="Watching this company">◉</span>{/if}</td>
              <td class="t" class:dash={placeCell(j) === '–'}>{placeCell(j)}</td>
              <td>{#if preparing === j.id}<span aria-busy="true">Starting…</span>{:else}<span class="dot {statusOf(j.state, seen.has(j.id))}"></span>{statusLabel(statusOf(j.state, seen.has(j.id)))}{/if}</td>
              <td title={j.why} class:dash={fitCell(j.fit) === '–'}>{fitCell(j.fit)}</td>
              <td class="t" class:dash={sourceText(j.source) === '–'} title={`Found ${foundText(j.found)}`}>{sourceText(j.source)}</td>
              <td class="pick" onclick={(e) => e.stopPropagation()} onkeydown={(e) => { if (e.key !== 'Escape') e.stopPropagation(); }}>{@render menu(j)}</td>
            </tr>
          {:else}
            <tr><td colspan="8" class="none">No jobs match this filter.</td></tr>
          {/each}
        </tbody>
      </table>
    </div>
    {#if open}
      <aside class="detail" aria-label="Job detail">
        <div class="dhead">
          <b>{open.title}</b>
          <button class="ghost" aria-label="Close detail" onclick={() => (openId = null)}>Close</button>
        </div>
        <div class="note">{open.company ?? 'Company not listed'} · {placeText(open)}</div>
        <div class="note"><span class="dot {statusOf(open.state, true)}"></span>{statusLabel(statusOf(open.state, true))} · {fitWord(open.fit)}</div>
        {#if open.why}<div class="note">{open.why}</div>{/if}
        <div class="note">Source: {sourceText(open.source)} · found {foundText(open.found)}</div>
        <ResumeGapPanel job={open.id} />
        <IntroPanel job={open.id} />
        <PracticePanel job={open.id} />
        <div class="acts">
          <button class="ghost" onclick={() => openPosting(open.url)}>Open posting</button>
          <button class="ghost" disabled={drafting !== null} aria-busy={drafting === `${open.id}:cover_letter`} onclick={() => writeDraft(open.id, 'cover_letter')}>{drafting === `${open.id}:cover_letter` ? 'Writing…' : 'Write cover letter'}</button>
          <button class="ghost" disabled={drafting !== null} aria-busy={drafting === `${open.id}:tailored_resume`} onclick={() => writeDraft(open.id, 'tailored_resume')}>{drafting === `${open.id}:tailored_resume` ? 'Writing…' : 'Tailor resume'}</button>
          <button disabled={preparing !== null} aria-busy={preparing === open.id} onclick={() => prepare(open.id)}>{preparing === open.id ? 'Opening…' : 'Prepare application'}</button>
          <button class="ghost" onclick={() => { const id = open.id; openId = null; remove([id]); }}>Delete</button>
        </div>
        {#if writingCost}<p class="note">Cover letters and tailored resumes: {writingCost.charAt(0).toLowerCase()}{writingCost.slice(1)}</p>{/if}
      </aside>
    {/if}
  </div>
{/if}
</ChatLayout>

<style>
  .eye { font-size: 10px; color: var(--accent); margin-left: 4px; opacity: 0.55; }
  .check { font-size: 11px; color: var(--accent); border: 1px solid var(--line); border-radius: var(--r-pill); padding: 0 6px; margin-left: 4px; white-space: nowrap; }
  .dash { color: var(--muted); }
  .spacer { flex: 1; }
  .btn { display: inline-flex; align-items: center; height: 26px; padding: 0 10px; border: 1px solid var(--border-control); border-radius: var(--r-sm); color: var(--ink); text-decoration: none; font-size: 12.5px; white-space: nowrap; }
  .bulk span { flex: 1; }
  .dot.new { background: var(--accent); border-color: var(--accent); }
  .dot.saved { background: var(--ok); border-color: var(--ok); }
  .dot.seen { background: transparent; }
  .bar { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  .find { flex: 1; max-width: 320px; }
  .count { margin-left: auto; white-space: nowrap; }
  .split { display: grid; grid-template-columns: 1fr; gap: 12px; align-items: start; }
  .split.with-detail { grid-template-columns: minmax(0, 1fr) 300px; }
  .plate { border: 1px solid var(--line); border-radius: var(--r-md); background: var(--surface); overflow-x: auto; }
  .plate td, .plate th { padding: 0 12px; height: 30px; vertical-align: middle; }
  .plate th { height: 26px; }
  .plate tr:last-child td { border-bottom: 0; }
  .t { max-width: 200px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .jr { cursor: pointer; }
  .jr:hover { background: var(--hover); }
  .jr.sel { background: var(--selected); }
  .jr:focus-visible { outline: 2px solid var(--focus-ring); outline-offset: -2px; }
  .none { color: var(--muted); }
  .pick { width: 28px; padding-right: 0; }
  .toast { position: fixed; right: 16px; bottom: 16px; z-index: 30; width: min(420px, calc(100vw - 32px)); max-height: 50vh; overflow-y: auto; background: var(--surface); border: 1px solid var(--line); border-radius: var(--r-md); box-shadow: var(--shadow-pop); padding: 10px 12px; display: flex; flex-direction: column; gap: 6px; }
  .toast p, .toast ul { margin: 0; }
  .toast .thead { display: flex; justify-content: space-between; align-items: center; }
  .toast .notes { padding-left: 18px; font-size: 12.5px; }
  .sr { position: absolute; width: 1px; height: 1px; overflow: hidden; clip: rect(0 0 0 0); }
  .menu { position: relative; }
  .menu summary { list-style: none; cursor: pointer; padding: 0 6px; border-radius: var(--r-sm); color: var(--muted); }
  .menu summary::-webkit-details-marker { display: none; }
  .menu summary:hover { background: var(--hover); }
  .pop { position: absolute; right: 0; top: 100%; z-index: 20; min-width: 150px; display: flex; flex-direction: column; gap: 2px; background: var(--surface); border: 1px solid var(--line); border-radius: var(--r-md); box-shadow: var(--shadow-pop); padding: 6px; }
  .pop button { justify-content: flex-start; text-align: left; }
  .pop hr { border: 0; border-top: 1px solid var(--line); margin: 4px 0; width: 100%; }
  .bulk { flex-wrap: wrap; }
  .bulk { display: flex; align-items: center; gap: 8px; padding: 4px 12px; border: 1px solid var(--line); border-radius: var(--r-md); background: var(--selected); }
  b { color: var(--ink); font-weight: 500; }
  .detail { position: sticky; top: 8px; max-height: calc(100vh - 16px); overflow-y: auto; border: 1px solid var(--line); border-radius: var(--r-md); background: var(--surface); padding: 12px; display: flex; flex-direction: column; gap: 8px; }
  .dhead { display: flex; align-items: flex-start; justify-content: space-between; gap: 8px; }
  .acts { display: flex; flex-direction: column; gap: 6px; align-items: stretch; margin-top: 4px; }
  .draft { display: flex; flex-direction: column; gap: 12px; max-width: 760px; margin: 16px 0; }
  .draft textarea { font: inherit; background: var(--paper); color: var(--ink); border: 1px solid var(--border-control); border-radius: var(--r-sm); padding: 8px 12px; }
  .row { display: flex; gap: 8px; }
  .pair { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); gap: 16px; align-items: start; }
  .add { display: flex; flex-direction: column; gap: 8px; }
  .add label { display: flex; flex-direction: column; gap: 4px; font-size: 12.5px; color: var(--muted); }
  .add label.filled { box-shadow: -3px 0 0 var(--accent); padding-left: 6px; }
  .add .startcheck { flex-direction: row; align-items: flex-start; gap: 8px; color: var(--body); }
  .add .row input { flex: 1; }
  .notes { margin: 0; padding-left: 18px; }
</style>
