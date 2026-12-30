<script lang="ts">
  import { tip } from '$lib/tips.svelte';
  import { plainError } from '$lib/errors';
  import { onMount } from 'svelte';
  import { commands, type ApplicationLine, type ProposalLine } from '$lib/bindings';
  import { agoText, appliedText, applicationName, boardColumns, cardTitle, columnHint, dropStatus, hasNoRole, importedText, isDue, matchesAttention, needsConfirm, needsYou, nextStep, isControlClick, sourceText, starsText, statusTone, statuses } from '$lib/applications';
  import { goto } from '$app/navigation';
  import { resolve } from '$app/paths';
  import { saveInterviewFile } from '$lib/calendar';
  import { orMake, nextWithGuide, wantsGuide, whenText } from '$lib/guide';
  import TbIcon from '$lib/turtlebox/TbIcon.svelte';
  import { actionWords } from '$lib/approvals';
  import FormChatBinding from '$lib/components/FormChatBinding.svelte';
  import { applicationFormFrom, applicationValues, type FormUpdate } from '$lib/formchat';
  import { handoff, takeHandoff } from '$lib/formchat-handoff.svelte';
  import TbStatTiles, { type StatTile } from '$lib/turtlebox/TbStatTiles.svelte';
  import ImportMenu from '$lib/components/ImportMenu.svelte';
  import TbSheet from '$lib/turtlebox/TbSheet.svelte';
  import ApplicationDetail from '$lib/components/ApplicationDetail.svelte';
  import ChatLayout from '$lib/components/ChatLayout.svelte';
  import ExtensionNudge from '$lib/components/ExtensionNudge.svelte';
  import EmptyState from '$lib/components/EmptyState.svelte';
  import TbGoLink from '$lib/turtlebox/TbGoLink.svelte';

  let waiting = $state<ProposalLine[]>([]);
  let apps = $state<ApplicationLine[]>([]);
  let error = $state('');
  let importResult = $state('');
  let importing = $state(false);

  async function calendar(id: number) {
    error = await saveInterviewFile(id);
  }

  /** Applications that have an interview guide. */
  let guides = $state<number[]>([]);
  // The path goes through resolve(); only the query is added after it.
  // eslint-disable-next-line svelte/no-navigation-without-resolve
  const openGuide = (a: ApplicationLine) => void goto(`${resolve('/applications/guide')}?id=${a.id}${orMake(a.id, guides)}`);

  const CLOSED = ['rejected', 'declined', 'withdrawn', 'closed'];
  const tiles: StatTile[] = $derived.by(() => {
    const active = apps.filter((a) => !CLOSED.includes(a.status)).length;
    const interviewing = apps.filter((a) => a.status.startsWith('interview')).length;
    const offers = apps.filter((a) => a.status === 'offer').length;
    return [
      { key: 'active', icon: 'paper-plane-tilt', tone: 'accent', value: String(active), label: 'Active applications', note: `${apps.length} in total` },
      { key: 'interview', icon: 'calendar', tone: 'ok', value: String(interviewing), label: 'Interviewing', noteTone: interviewing ? 'ok' : undefined, note: interviewing ? 'Good news' : 'None yet' },
      { key: 'waiting', icon: 'envelope', tone: 'warn', value: String(waiting.length), label: 'Waiting on you', note: waiting.length ? 'CeeVee needs a decision' : 'Nothing to approve', noteTone: waiting.length ? 'warn' : undefined },
      { key: 'offers', icon: 'handshake', tone: 'ok', value: String(offers), label: 'Offers', note: '', inverse: true }
    ];
  });
  const now = new Date();
  const today = now.toISOString().slice(0, 10);
  const guided = $derived(nextWithGuide(apps, guides, today));

  /** Save a change to an application's deadline, follow-up date or excitement. */
  async function plan(a: ApplicationLine, change: { deadline?: string; follow_up_on?: string; excitement?: number }) {
    error = '';
    const next = { deadline: a.deadline, follow_up_on: a.follow_up_on, excitement: a.excitement, ...change };
    const r = await commands.setApplicationPlan(a.id, next.deadline, next.follow_up_on, next.excitement);
    if (r.status !== 'ok') error = plainError(r.error).text;
    await load();
  }

  async function exportList() {
    error = '';
    const r = await commands.exportApplicationsCsv();
    if (r.status !== 'ok') {
      error = plainError(r.error).text;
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

  async function importList(files: ArrayLike<File>) {
    const file = files[0];
    if (!file) return;
    importing = true;
    importResult = '';
    error = '';
    try {
      const r = await commands.importApplications(await file.text());
      if (r.status === 'ok') importResult = importedText(r.data);
      else error = plainError(r.error).text;
      await load();
    } catch (e) {
      error = `Could not read the file: ${String(e)}`;
    } finally {
      importing = false;
    }
  }

  /** Home links here with ?open=<id>; open that one once, not again after each reload. */
  let deepLinked = false;
  async function load() {
    try {
      const r = await commands.listProposals();
      if (r.status === 'ok') waiting = r.data;
      else error = plainError(r.error).text;
      const a = await commands.listApplications();
      if (a.status === 'ok') apps = a.data;
      else error = plainError(a.error).text;
      const g = await commands.interviewGuides();
      if (g.status === 'ok') guides = g.data;
      const want = deepLinked ? 0 : Number(new globalThis.URLSearchParams(globalThis.location.search).get('open'));
      if (want && apps.some((x) => x.id === want)) { openId = want; deepLinked = true; }
    } catch (e) {
      error = `Running outside the desktop app: ${String(e)}`;
    }
  }
  onMount(load);

  async function approve(id: number) {
    error = '';
    const r = await commands.approveProposal(id);
    if (r.status === 'ok') await load();
    else error = plainError(r.error).text;
  }

  async function skip(id: number) {
    const r = await commands.skipProposal(id);
    if (r.status === 'ok') await load();
    else error = plainError(r.error).text;
  }

  // The list is the default; the board only when that was the last view chosen.
  const VIEW_KEY = 'ceevee.applications.view';
  let view = $state<'board' | 'table'>(globalThis.localStorage?.getItem(VIEW_KEY) === 'board' ? 'board' : 'table');
  function setView(v: 'board' | 'table') {
    view = v;
    try { globalThis.localStorage?.setItem(VIEW_KEY, v); } catch { /* storage unavailable: keep the choice for this visit */ }
  }
  // Tips for this page. Each shows once, at most one a day (see lib/tips.ts).
  $effect(() => {
    if (apps.some((a) => a.interview_at !== '')) tip('interview-calendar');
    if (apps.some((a) => a.status === 'interview')) tip('practice');
    if (view === 'board' && apps.length > 0) tip('drag-card');
    if (apps.some((a) => a.status === 'sent' && !a.follow_up_on && Date.now() - Date.parse(a.last_activity) > 7 * 86_400_000)) tip('follow-up');
  });
  let expanded = $state<Set<string>>(new Set());
  let focus = $state<string | null>(null);
  const shown = $derived(focus ? apps.filter((a) => matchesAttention(a, focus!, today)) : apps);
  const columns = $derived(boardColumns(shown, 5, expanded));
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
    const r = await commands.addApplication(company, title, status, null);
    if (r.status === 'ok') {
      company = '';
      title = '';
      adding = false;
      start = '';
      filled = [];
      await load();
    } else error = plainError(r.error).text;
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
    if (r.status !== 'ok') error = plainError(r.error).text;
  }
  const attention = $derived(needsYou(apps, today));
  const flat = $derived(statuses.flatMap((st) => shown.filter((a) => a.status === st.value)));

  /** Fixing a title in place, for jobs CeeVee could not read the role of. */
  let editing = $state<number | null>(null);
  let editTitle = $state('');
  function startEdit(a: ApplicationLine) {
    editing = a.id;
    editTitle = hasNoRole(a) ? '' : a.title;
  }
  async function saveTitle(a: ApplicationLine) {
    const t = editTitle.trim();
    if (t === '') return;
    error = '';
    const r = await commands.setApplicationTitle(a.id, t);
    if (r.status !== 'ok') error = plainError(r.error).text;
    editing = null;
    await load();
  }

  async function keep(id: number) {
    error = '';
    const r = await commands.confirmFoundJob(id);
    if (r.status !== 'ok') error = plainError(r.error).text;
    await load();
  }

  async function remove(id: number) {
    error = '';
    const r = await commands.dismissFoundJob(id);
    if (r.status !== 'ok') error = plainError(r.error).text;
    await load();
  }

  async function toNetwork(id: number) {
    error = '';
    const r = await commands.moveFoundJobToNetwork(id);
    if (r.status !== 'ok') error = plainError(r.error).text;
    await load();
  }

  /** The application whose full details are open in the modal. */
  let openId = $state<number | null>(null);
  const openApp = $derived(apps.find((a) => a.id === openId) ?? null);
  function openCard(e: MouseEvent, a: ApplicationLine) {
    if (!isControlClick(e.target)) openId = a.id;
  }

  /** Close any open card menu when a click lands outside it, or on Escape. */
  function closeMenus(e: MouseEvent) {
    // eslint-disable-next-line no-undef
    const inside = (e.target as Element | null)?.closest?.('details.menu');
     
    for (const d of document.querySelectorAll('details.menu[open]')) if (d !== inside) d.removeAttribute('open');
  }
   
  function menuKey(e: KeyboardEvent) {
     
    if (e.key === 'Escape') for (const d of document.querySelectorAll('details.menu[open]')) d.removeAttribute('open');
  }

  /** Close the card's menu after choosing something from it. */
   
  function closeMenu(e: Event) {
    (e.currentTarget as HTMLElement).closest('details')?.removeAttribute('open');
  }
</script>
<svelte:window onclick={closeMenus} onkeydown={menuKey} />
{#snippet menu(a: ApplicationLine)}
  <details class="menu">
    <summary aria-label={`More for ${applicationName(a)}`}>⋯</summary>
    <div class="pop" role="menu">
      <span class="note">Move to</span>
      {#each statuses as st (st.value)}
        {#if st.value !== a.status}<button class="ghost" role="menuitem" onclick={(e) => { closeMenu(e); move(a.id, st.value); }}>{st.label}</button>{/if}
      {/each}
      <hr />
      <button class="ghost" role="menuitem" onclick={(e) => { closeMenu(e); startEdit(a); }}>Fix job title</button>
      {#if a.origin === 'email'}<button class="ghost" role="menuitem" onclick={(e) => { closeMenu(e); remove(a.id); }}>Remove</button>{/if}
    </div>
  </details>
{/snippet}
{#snippet guideLink(a: ApplicationLine)}
  {#if wantsGuide(a, guides)}<button class="link guide" onclick={() => openGuide(a)}>{guides.includes(a.id) ? 'Open the guide' : 'Make the guide'}</button>{/if}
{/snippet}
{#snippet titleEdit(a: ApplicationLine)}
  <form class="fix" onsubmit={(e) => { e.preventDefault(); saveTitle(a); }}>
    <input aria-label={`Job title at ${a.company ?? 'the company'}`} placeholder="What was the job title? Press Enter to keep it" bind:value={editTitle} required />
    <button type="button" class="ghost" onclick={() => (editing = null)}>Cancel</button>
  </form>
{/snippet}
{#snippet bar()}
<header class="head">
  <div class="titles">
    <span class="label">Applications</span>
    <p class="sub">Every job you've applied to, and where it stands.</p>
  </div>
  <div class="tools">
    <div class="seg" role="group" aria-label="View">
      <button class:on={view === 'board'} aria-pressed={view === 'board'} onclick={() => setView('board')}>Board</button>
      <button class:on={view === 'table'} aria-pressed={view === 'table'} onclick={() => setView('table')}>Table</button>
    </div>
    <ImportMenu busy={importing} items={[{ label: 'Spreadsheet (.csv)', accept: '.csv,text/csv', onfiles: importList }]} />
    <button class="ghost" onclick={exportList} disabled={apps.length === 0} title={apps.length === 0 ? 'Add an application first' : ''}>Export CSV</button>
    <button class="primary" onclick={() => (adding = !adding)}>Add application</button>
  </div>
</header>
{/snippet}
<ChatLayout {bar}>
<ExtensionNudge />

{#if error}<p role="alert">{error}</p>{/if}
{#if importResult}<p role="status">{importResult}</p>{/if}
{#if attention.length > 0}
  <section class="needs" aria-label="Needs you">
    <b>Needs you</b>
    {#each attention as n (n.key)}
      <button class="chip" class:on={focus === n.key} aria-pressed={focus === n.key} title={focus === n.key ? 'Show everything again' : 'Show only these'} onclick={() => (focus = focus === n.key ? null : n.key)}>{n.count} {n.label}</button>
    {/each}
    {#if focus}<button class="ghost clear" onclick={() => (focus = null)}>Show all</button>{/if}
  </section>
{/if}
{#if guided}
  <section class="ready" aria-label="Interview guide">
    <span class="tile"><TbIcon name="notebook" weight="duotone" size={22} /></span>
    <div>
      <h2>Your interview guide for {guided.company ?? guided.title} is ready</h2>
      <p class="sub">{whenText(guided.interview_at)}. Who you will meet, questions to practice and what to ask.</p>
    </div>
    <button class="primary" onclick={() => guided && openGuide(guided)}>Open the guide</button>
  </section>
{/if}
<TbStatTiles tiles={tiles} />
{#if adding}
  <TbSheet title={title || 'New application'} sub={company || 'Tell CeeVee or fill in the form'} icon="kanban" onclose={() => (adding = false)} testid="application-add-sheet">
    <form class="add" onsubmit={(e) => { e.preventDefault(); add(); }}>
      <label class:filled={filled.includes('company')}>Company <input bind:value={company} required oninput={() => (filled = filled.filter((k) => k !== 'company'))} /></label>
      <label class:filled={filled.includes('title')}>Job title <input bind:value={title} required oninput={() => (filled = filled.filter((k) => k !== 'title'))} /></label>
      <label class:filled={filled.includes('status')}>
        Status
        <select bind:value={status} onchange={() => (filled = filled.filter((k) => k !== 'status'))}>
          {#each statuses as st (st.value)}<option value={st.value}>{st.label}</option>{/each}
        </select>
      </label>
      <div class="row"><button class="primary" type="submit">Add application</button></div>
    </form>
    <FormChatBinding
      form="application"
      values={() => applicationValues({ company, title, status })}
      onfill={fromChat}
      intro="Tell me about it, such as: I applied to Acme as a product manager last week. I fill in the form. Nothing is added until you choose Add application."
      placeholder="Describe the application"
      chips={['I applied to Acme as a product manager last week']}
      remember={false}
      {start}
      compact />
</TbSheet>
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
  <div class="board" style:grid-template-columns={columns.map((c) => (c.total === 0 ? 'minmax(110px, 0.5fr)' : 'minmax(190px, 1.5fr)')).join(' ')}>
    {#each columns as c (c.key)}
      <section
        class="col"
        class:over={over === c.key && canDrop(c.key)}
        class:empty={c.total === 0}
        aria-label={c.label}
        ondragover={(e) => { if (canDrop(c.key)) { e.preventDefault(); over = c.key; } }}
        ondragleave={() => { if (over === c.key) over = null; }}
        ondrop={(e) => { e.preventDefault(); drop(c.key); }}
      >
        <h2>{c.label} <span class="note">{c.total}</span></h2>
        {#if c.total === 0}<p class="hint">{columnHint(c.key)}</p>{/if}
        <ul class="cards">
          {#each c.cards as a (a.id)}
            <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
            <li class={`tone-${statusTone(a.status)}`} draggable="true" class:drag={dragging?.id === a.id} ondragstart={() => (dragging = a)} ondragend={() => { dragging = null; over = null; }} onclick={(e) => openCard(e, a)}>
              <div class="top">
                <button class="titlebtn" onclick={() => (openId = a.id)} aria-label={`Details of ${applicationName(a)}`}><b class:unknown={hasNoRole(a)}>{cardTitle(a)}</b></button>
                {@render menu(a)}
              </div>
              <span class="note">{a.company ?? 'Company not listed'}</span>
              {#if editing === a.id}{@render titleEdit(a)}{/if}
              {#if appliedText(a, now)}<span class="note">{appliedText(a, now)}</span>{/if}
              {#if nextStep(a, today)}<span class="next" class:due={isDue(a.follow_up_on, today)}>{nextStep(a, today)}{#if starsText(a.excitement)} · {starsText(a.excitement)}{/if}</span>{/if}
              {@render guideLink(a)}
              {#if a.interview_at}<button class="link" onclick={() => calendar(a.id)}>Add to calendar</button>{/if}
              <span class="meta">{needsConfirm(a) ? '' : `${sourceText(a)} · `}active {agoText(a.last_activity, now)}</span>
              {#if needsConfirm(a)}
                <p class="ask">Found in your email. Is this right?</p>
                <div class="row">
                  <button onclick={() => keep(a.id)}>Looks right</button>
                  <button class="ghost" onclick={() => startEdit(a)}>Fix</button>
                  <button class="ghost" onclick={() => remove(a.id)}>Not a job</button>
                  <button class="ghost" onclick={() => toNetwork(a.id)} title="This is a recruiter or search firm, not a job. It goes to Network.">Move to Network</button>
                </div>
              {/if}
            </li>
          {/each}
        </ul>
        {#if c.more > 0}<button class="ghost more" onclick={() => expand(c.key)}>+{c.more} more</button>{/if}
      </section>
    {/each}
  </div>
{:else if apps.length > 0}
  <div class="tablewrap">
    <table>
      <thead>
        <tr><th>Role</th><th>Company</th><th>Status</th><th>Applied</th><th>Last activity</th><th>Next step</th><th>Plan</th><th>Source</th><th></th></tr>
      </thead>
      <tbody>
        {#each flat as a (a.id)}
          <tr class={`tone-${statusTone(a.status)} openable`} onclick={(e) => openCard(e, a)}>
            <td>
              <button class="titlebtn" onclick={() => (openId = a.id)} aria-label={`Details of ${applicationName(a)}`}><b class:unknown={hasNoRole(a)}>{cardTitle(a)}</b></button>
              {#if editing === a.id}{@render titleEdit(a)}{/if}
              {#if needsConfirm(a)}
                <div class="row">
                  <button onclick={() => keep(a.id)}>Looks right</button>
                  <button class="ghost" onclick={() => startEdit(a)}>Fix</button>
                  <button class="ghost" onclick={() => remove(a.id)}>Not a job</button>
                  <button class="ghost" onclick={() => toNetwork(a.id)} title="This is a recruiter or search firm, not a job. It goes to Network.">Move to Network</button>
                </div>
              {/if}
            </td>
            <td>{a.company ?? '—'}</td>
            <td>
              <select class={`badge tone-${statusTone(a.status)}`} aria-label={`Status of ${applicationName(a)}`} value={a.status} onchange={(e) => move(a.id, e.currentTarget.value)}>
                {#each statuses as st (st.value)}<option value={st.value}>{st.label}</option>{/each}
              </select>
            </td>
            <td class="note">{appliedText(a, now).replace('Applied ', '') || '—'}</td>
            <td class="note">{agoText(a.last_activity, now) || '—'}</td>
            <td class:due={isDue(a.follow_up_on, today)}>
              {nextStep(a, today) || '—'}
              {@render guideLink(a)}
              {#if a.interview_at}<button class="link" onclick={() => calendar(a.id)}>Add to calendar</button>{/if}
            </td>
            <td>
              <span class="plan">
                <label>Deadline <input type="date" value={a.deadline} onchange={(e) => plan(a, { deadline: e.currentTarget.value })} /></label>
                <label>Follow up <input type="date" value={a.follow_up_on} onchange={(e) => plan(a, { follow_up_on: e.currentTarget.value })} /></label>
                <select aria-label={`Excitement for ${applicationName(a)}`} value={a.excitement} onchange={(e) => plan(a, { excitement: Number(e.currentTarget.value) })}>
                  <option value={0}>Excitement</option>
                  {#each [1, 2, 3, 4, 5] as n (n)}<option value={n}>{starsText(n)}</option>{/each}
                </select>
              </span>
            </td>
            <td class="note">{sourceText(a)}</td>
            <td>{@render menu(a)}</td>
          </tr>
        {/each}
      </tbody>
    </table>
  </div>
{/if}
{#if waiting.length === 0 && apps.length === 0 && !error && !adding}
  <EmptyState title="No applications yet"><p>Applications you start appear here with their status. <TbGoLink to="Add application" onclick={() => (adding = true)}>Add an application</TbGoLink> you applied to elsewhere, or <TbGoLink to="/inbox">sign in with Gmail</TbGoLink> and CeeVee finds the ones already in your mail.</p></EmptyState>
{/if}
{#if openApp}
  <ApplicationDetail app={openApp} {today} {guides} onclose={() => (openId = null)} onchanged={load} />
{/if}
</ChatLayout>

<style>
  .head { flex: 1; min-width: 0; display: flex; align-items: flex-start; justify-content: space-between; gap: 12px; flex-wrap: wrap; }
  .titles { display: flex; flex-direction: column; gap: 2px; }
  .sub { margin: 0; color: var(--muted); font-size: 12.5px; }
  .tools { display: flex; gap: 8px; align-items: center; flex-wrap: wrap; justify-content: flex-end; margin-left: auto; }
  .needs { display: flex; flex-wrap: wrap; gap: 8px; align-items: center; border: 1px solid var(--accent); background: var(--accent-soft); border-radius: 14px; padding: 8px 12px; font-size: 13px; }
  .chip { cursor: pointer; font: inherit; background: var(--surface); border: 0; box-shadow: var(--sheen), var(--elev-1); border-radius: var(--r-pill); padding: 2px 10px; color: var(--ink); }
  .chip:hover { background: var(--hover); }
  .chip.on { outline: 2px solid var(--accent); }
  .clear { margin-left: auto; }
  .ready { display: flex; flex-wrap: wrap; gap: 14px; align-items: center; background: var(--surface); box-shadow: var(--sheen), var(--elev-1); border-radius: 16px; padding: 14px 18px; }
  .ready div { flex: 1 1 280px; min-width: 0; }
  .ready h2 { font-size: 15px; margin: 0 0 2px; }
  .tile { width: 40px; height: 40px; border-radius: 12px; flex: none; display: grid; place-items: center; color: var(--accent); background: color-mix(in srgb, var(--accent) 14%, var(--raised)); }
  .guide { font-size: 12.5px; display: block; white-space: nowrap; }
  .ask { margin: 2px 0 0; font-size: 12px; color: var(--accent); }
  .pair { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); gap: 16px; align-items: start; }
  @media (max-width: 900px) { .pair { grid-template-columns: minmax(0, 1fr); } }
  .filled { box-shadow: -3px 0 0 var(--accent); padding-left: 6px; }
  .link { background: none; border: 0; padding: 0; height: auto; color: inherit; text-decoration: underline; cursor: pointer; font: inherit; }
  .disabled { opacity: 0.5; }
  h2 { font-size: 13px; margin: 0 0 8px; display: flex; gap: 6px; align-items: baseline; }
  .board { display: grid; gap: 8px; align-items: start; overflow-x: auto; }
  .col.empty { background: transparent; border-style: dashed; }
  .hint { margin: 0; font-size: 11.5px; color: var(--muted); }
  .top { display: flex; justify-content: space-between; gap: 6px; align-items: flex-start; }
  .titlebtn { background: none; border: 0; box-shadow: none; padding: 0; height: auto; text-align: left; cursor: pointer; font: inherit; }
  .unknown { color: var(--muted); font-style: italic; }
  .next { font-size: 12.5px; color: var(--body); }
  .meta { font-size: 11.5px; color: var(--muted); }
  .fix { display: flex; gap: 6px; flex-wrap: wrap; }
  .fix input { flex: 1; min-width: 120px; }
  .menu { position: relative; }
  .menu summary { list-style: none; cursor: pointer; padding: 0 6px; border-radius: 10px; color: var(--muted); }
  .menu summary::-webkit-details-marker { display: none; }
  .menu summary:hover { background: var(--hover); }
  .pop { position: absolute; right: 0; top: 100%; z-index: 20; min-width: 150px; display: flex; flex-direction: column; gap: 2px; background: var(--surface); border: 0; box-shadow: var(--sheen), var(--elev-1); border-radius: 14px; box-shadow: var(--shadow-pop); padding: 6px; }
  .pop button { justify-content: flex-start; text-align: left; }
  .pop hr { border: 0; border-top: 1px solid var(--line); margin: 4px 0; width: 100%; }
  .cards li { border-left: 3px solid var(--line); }
  .cards li.tone-active, tr.tone-active td:first-child { border-left: 3px solid var(--accent); }
  .cards li.tone-good, tr.tone-good td:first-child { border-left: 3px solid var(--ok); }
  .cards li.tone-open { border-left: 3px solid var(--control); }
  .cards li.tone-ended { border-left: 3px solid var(--danger); }
  tr.tone-open td:first-child { border-left: 3px solid var(--control); }
  tr.tone-ended td:first-child { border-left: 3px solid var(--danger); }
  .badge { border-radius: var(--r-pill); }
  .badge.tone-active { border-color: var(--accent); }
  .badge.tone-good { border-color: var(--ok); }
  .badge.tone-ended { border-color: var(--danger); }
  .tablewrap { overflow-x: auto; }
  table { width: 100%; border-collapse: collapse; font-size: 13px; }
  th { text-align: left; font-weight: 500; color: var(--muted); font-size: 12px; padding: 4px 8px; border-bottom: 1px solid var(--line); }
  td { padding: 6px 8px; border-bottom: 1px solid var(--line); vertical-align: top; }
  .col { background: var(--sunken); border: 0; box-shadow: var(--well); border-radius: 16px; padding: 10px; min-width: 0; }
  .cards { list-style: none; padding: 0; margin: 0; display: flex; flex-direction: column; gap: 6px; }
  .cards li { border: 0; box-shadow: var(--sheen), var(--elev-1); background: var(--raised-2); transition: transform .15s, box-shadow .15s; border-radius: 10px; padding: 8px; display: flex; flex-direction: column; gap: 4px; }
  .cards select { width: 100%; }
  .col.over { outline: 2px dashed var(--focus-ring); outline-offset: -2px; }
  .cards li[draggable='true'] { cursor: pointer; }
  tr.openable { cursor: pointer; }
  .cards li.drag { opacity: 0.5; }
  .more { width: 100%; margin-top: 6px; }
  .waiting { border: 0; box-shadow: var(--sheen), var(--elev-1); border-radius: 14px; padding: 8px; background: var(--surface); }
  .waiting .cards { flex-direction: row; flex-wrap: wrap; }
  .waiting .cards li { min-width: 220px; flex: 1; }
  .plan { display: flex; gap: 8px; align-items: center; margin-left: auto; font-size: 12px; color: var(--muted); }
  .plan label { display: flex; gap: 4px; align-items: center; }
  .due { color: var(--accent); font-weight: 500; }
  b { color: var(--ink); font-weight: 500; }
  .row { display: flex; gap: 6px; flex-wrap: wrap; }
  .row button { white-space: nowrap; padding: 0 10px; flex: 0 0 auto; }
  .add { max-width: 480px; display: flex; flex-direction: column; gap: 8px; border: 0; box-shadow: var(--sheen), var(--elev-1); border-radius: 14px; background: var(--surface); padding: 12px; }
  .add label { display: flex; flex-direction: column; gap: 4px; font-size: 12px; color: var(--muted); }
</style>
