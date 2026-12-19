<script lang="ts">
  /* global HTMLDialogElement, sessionStorage */
  // The whole story of one application in a large two-column dialog: the facts, every link, every
  // document and all the correspondence on the left, and the chat on the right so the person can work
  // on it by talking. The actions are the same as on the card (move, fix the title, remove, open the email).
  import { goto } from '$app/navigation';
  import { SvelteSet } from 'svelte/reactivity';
  import { resolve } from '$app/paths';
  import { commands, type ApplicationDetail_Serialize as ApplicationDetail, type ApplicationLine } from '$lib/bindings';
  import { agoText, applicationName, applicationFocus, cardTitle, fullDateText, hasNoRole, needsConfirm, nextStep, sourceText, starsText, statusLabel, statuses, stepText } from '$lib/applications';
  import ChatPane from './ChatPane.svelte';

  let { app, today, onclose, onchanged }: { app: ApplicationLine; today: string; onclose: () => void; onchanged: () => void } = $props();

  let dialog: HTMLDialogElement | undefined = $state();
  let detail = $state<ApplicationDetail | null>(null);
  let error = $state('');
  let fixing = $state(false);
  let title = $state('');
  let showChat = $state(true);
  const openMail = new SvelteSet<number>();
  const now = new Date();

  $effect(() => {
    if (dialog && !dialog.open) dialog.showModal();
  });

  async function loadDetail(id: number) {
    try {
      const r = await commands.applicationDetail(id);
      if (r.status === 'ok') detail = r.data;
      else error = r.error;
    } catch (e) {
      error = String(e);
    }
  }
  $effect(() => {
    const id = app.id;
    detail = null;
    void loadDetail(id);
  });

  async function run(p: Promise<{ status: string; error?: string }>, closeAfter = false) {
    error = '';
    const r = await p;
    if (r.status !== 'ok') {
      error = r.error ?? 'That did not work.';
      return;
    }
    onchanged();
    void loadDetail(app.id);
    if (closeAfter) onclose();
  }
  const open = (url: string) => void commands.openPosting(url);
  const gmail = $derived(detail?.emails.findLast((m) => m.open_url) ?? null);
  const focus = $derived(applicationFocus(app, detail?.emails ?? [], detail?.documents ?? []));

  function toggleMail(i: number) {
    if (openMail.has(i)) openMail.delete(i);
    else openMail.add(i);
  }
  async function openDoc(id: number) {
    try {
      sessionStorage.setItem('ceevee.openDoc', String(id));
    } catch {
      // Without storage the Documents page just opens on its list.
    }
    onclose();
    await goto(resolve('/documents'));
  }
</script>

<dialog bind:this={dialog} onclose={onclose} onclick={(e) => { if (e.target === dialog) onclose(); }} aria-labelledby="ad-title" class:chat={showChat}>
  <header>
    <div>
      <h2 id="ad-title" class:unknown={hasNoRole(app)}>{cardTitle(app)}</h2>
      <p class="note">{app.company ?? 'Company not listed'} · <span class="badge">{statusLabel(app.status)}</span></p>
    </div>
    <div class="head-actions">
      <button class="ghost" aria-pressed={showChat} onclick={() => (showChat = !showChat)}>{showChat ? 'Hide chat' : 'Ask CeeVee'}</button>
      <button class="ghost" onclick={onclose} aria-label="Close">✕</button>
    </div>
  </header>

  <div class="body">
    <div class="details">
      {#if error}<p role="alert">{error}</p>{/if}
      {#if needsConfirm(app)}
        <p class="found">CeeVee found this in your email and is not sure it is a real job. Read the emails below, then keep it or mark it as not a job.</p>
      {/if}

      <dl>
        <dt>Where it came from</dt><dd>{sourceText(app)}</dd>
        <dt>Added</dt><dd>{fullDateText(detail?.created_at) || '—'}</dd>
        {#if app.applied_at}<dt>Applied</dt><dd>{fullDateText(app.applied_at)} ({agoText(app.applied_at, now)})</dd>{/if}
        <dt>Last activity</dt><dd>{fullDateText(app.last_activity)} ({agoText(app.last_activity, now)})</dd>
        {#if nextStep(app, today)}<dt>Next step</dt><dd>{nextStep(app, today)}</dd>{/if}
        {#if app.deadline}<dt>Deadline</dt><dd>{fullDateText(app.deadline)}</dd>{/if}
        {#if app.follow_up_on}<dt>Follow up</dt><dd>{fullDateText(app.follow_up_on)}</dd>{/if}
        {#if starsText(app.excitement)}<dt>Excitement</dt><dd>{starsText(app.excitement)}</dd>{/if}
      </dl>

      <section aria-label="Links">
        <h3>Links {#if detail}<span class="note">{detail.links.length}</span>{/if}</h3>
        {#if !detail}<p class="note">Loading…</p>
        {:else if detail.links.length === 0}<p class="note">No links yet. When you start the application, the posting and the form show up here.</p>
        {:else}
          <ul class="plain">
            {#each detail.links as l (l.url)}
              <li><span class="note">{l.label}</span> <button class="link" onclick={() => open(l.url)}>{l.url}</button></li>
            {/each}
          </ul>
        {/if}
      </section>

      <section aria-label="Documents">
        <h3>Documents {#if detail}<span class="note">{detail.documents.length}</span>{/if}</h3>
        {#if !detail}<p class="note">Loading…</p>
        {:else if detail.documents.length === 0}<p class="note">No documents yet. The tailored resume and cover letter appear here once they are written.</p>
        {:else}
          <ul class="plain">
            {#each detail.documents as d (d.id)}
              <li><span>{d.title}</span> <button class="link" onclick={() => openDoc(d.id)}>Open</button></li>
            {/each}
          </ul>
        {/if}
      </section>

      <section aria-label="Correspondence">
        <h3>Correspondence {#if detail}<span class="note">{detail.emails.length}</span>{/if}</h3>
        {#if !detail}<p class="note">Loading…</p>
        {:else if detail.emails.length === 0}<p class="note">No emails are linked to this application.</p>
        {:else}
          <ol class="mail">
            {#each detail.emails as m, i (i)}
              <li class:out={m.direction === 'out'}>
                <b>{m.subject || '(no subject)'}</b>
                <span class="note">{m.direction === 'out' ? 'You sent' : 'From'} {m.from}{#if m.received_at} · {fullDateText(m.received_at)}{/if}</span>
                {#if m.summary}<span>{m.summary}</span>{/if}
                {#if openMail.has(i)}<span class="note full">{m.body}</span>{:else if m.excerpt}<span class="note excerpt">{m.excerpt}</span>{/if}
                <span class="row">
                  {#if m.body.length > m.excerpt.length}<button class="link" aria-expanded={openMail.has(i)} onclick={() => toggleMail(i)}>{openMail.has(i) ? 'Show less' : 'Read the whole email'}</button>{/if}
                  {#if m.open_url}<button class="link" onclick={() => open(m.open_url!)}>Open in Gmail</button>{/if}
                </span>
              </li>
            {/each}
          </ol>
        {/if}
      </section>

      <section aria-label="Status history">
        <h3>History</h3>
        {#if detail}
          <ol class="plain">
            {#each detail.history as s, i (i)}
              <li><span>{stepText(s)}</span> <span class="note">{fullDateText(s.at)}</span></li>
            {/each}
          </ol>
        {/if}
      </section>

      {#if fixing}
        <form class="fix" onsubmit={(e) => { e.preventDefault(); const t = title.trim(); if (t) void run(commands.setApplicationTitle(app.id, t)).then(() => (fixing = false)); }}>
          <input aria-label={`Job title at ${app.company ?? 'the company'}`} placeholder="What was the job title?" bind:value={title} required />
          <button type="submit">Save</button>
          <button type="button" class="ghost" onclick={() => (fixing = false)}>Cancel</button>
        </form>
      {/if}
    </div>

    {#if showChat}
      <aside class="pane" aria-label="Chat about this application"><ChatPane {focus} compact /></aside>
    {/if}
  </div>

  <footer>
    <label class="move">Move to
      <select aria-label={`Status of ${applicationName(app)}`} value={app.status} onchange={(e) => run(commands.setApplicationStatus(app.id, e.currentTarget.value))}>
        {#each statuses as st (st.value)}<option value={st.value}>{st.label}</option>{/each}
      </select>
    </label>
    <span class="spacer"></span>
    {#if gmail?.open_url}<button class="ghost" onclick={() => open(gmail.open_url!)}>Open email</button>{/if}
    <button class="ghost" onclick={() => { title = hasNoRole(app) ? '' : app.title; fixing = true; }}>Fix job title</button>
    {#if needsConfirm(app)}<button onclick={() => run(commands.confirmFoundJob(app.id))}>Looks right</button>{/if}
    {#if app.origin === 'email'}<button class="ghost danger" onclick={() => run(commands.dismissFoundJob(app.id), true)}>Not a job</button>{/if}
  </footer>
</dialog>

<style>
  dialog { width: min(760px, calc(100vw - 32px)); height: min(860px, calc(100vh - 32px)); border: 0; box-shadow: var(--sheen), var(--elev-1); background: var(--paper); color: var(--body);
    padding: 0; border-radius: 18px; box-shadow: var(--shadow-pop); }
  dialog.chat { width: min(1240px, calc(100vw - 32px)); }
  dialog[open] { display: flex; flex-direction: column; overflow: hidden; }
  dialog::backdrop { background: rgb(28 28 28 / 0.45); }
  header { display: flex; justify-content: space-between; gap: 12px; align-items: flex-start; padding: 16px 24px 12px; border-bottom: 1px solid var(--line); }
  .head-actions { display: flex; gap: 8px; align-items: center; }
  .body { flex: 1; min-height: 0; display: grid; grid-template-columns: minmax(0, 1fr); }
  dialog.chat .body { grid-template-columns: minmax(0, 1fr) 380px; }
  @media (max-width: 900px) { dialog.chat .body { grid-template-columns: minmax(0, 1fr); } .pane { display: none; } }
  .details { overflow-y: auto; padding: 16px 24px; display: flex; flex-direction: column; gap: 16px; }
  .pane { border-left: 1px solid var(--line); padding: 12px 16px; overflow-y: auto; min-height: 0; background: var(--sidebar); }
  h2 { margin: 0; font-size: 17px; color: var(--ink); }
  h3 { margin: 0 0 6px; font-size: 13px; display: flex; gap: 6px; align-items: baseline; }
  .unknown { color: var(--muted); font-style: italic; }
  .note { font-size: 12.5px; color: var(--muted); margin: 0; }
  .found { margin: 0; font-size: 13px; color: var(--ink); background: var(--accent-soft); border-radius: 10px; padding: 6px 10px; }
  dl { display: grid; grid-template-columns: max-content 1fr; gap: 4px 16px; margin: 0; font-size: 13px; }
  dt { color: var(--muted); }
  dd { margin: 0; overflow-wrap: anywhere; }
  ul, ol { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 8px; font-size: 13px; }
  .plain li { display: flex; gap: 8px; align-items: baseline; flex-wrap: wrap; overflow-wrap: anywhere; }
  .mail li { display: flex; flex-direction: column; gap: 2px; border: 0; box-shadow: var(--sheen), var(--elev-1); border-radius: 10px; padding: 8px; background: var(--surface); }
  .mail li.out { border-left: 3px solid var(--accent); }
  .excerpt, .full { white-space: pre-wrap; }
  .row { display: flex; gap: 12px; }
  .link { background: none; border: 0; padding: 0; height: auto; color: inherit; text-decoration: underline; cursor: pointer; font: inherit; text-align: left; overflow-wrap: anywhere; }
  .fix { display: flex; gap: 6px; flex-wrap: wrap; }
  .fix input { flex: 1; min-width: 160px; }
  footer { display: flex; gap: 8px; align-items: center; flex-wrap: wrap; padding: 12px 24px; border-top: 1px solid var(--line); }
  .spacer { flex: 1; }
  .move { display: flex; gap: 6px; align-items: center; font-size: 12.5px; color: var(--muted); }
  .danger { color: var(--danger); }
  b { color: var(--ink); font-weight: 500; }
</style>
