<script lang="ts">
  import { plainError } from '$lib/errors';
  /* global sessionStorage */
  // The whole story of one application in the side sheet: the facts, every link, every
  // document and all the correspondence. The chat is the panel on the right of the app. The actions are the same as on the card (move, fix the title, remove, open the email).
  import { goto } from '$app/navigation';
  import { SvelteSet } from 'svelte/reactivity';
  import { resolve } from '$app/paths';
  import { commands, type ApplicationDetail_Serialize as ApplicationDetail, type ApplicationLine } from '$lib/bindings';
  import { agoText, applicationName, applicationFocus, cardTitle, fullDateText, hasNoRole, needsConfirm, nextStep, sourceText, starsText, statusLabel, statuses, stepText } from '$lib/applications';
  import { orMake, wantsGuide } from '$lib/guide';
  import TbSheet from '$lib/turtlebox/TbSheet.svelte';
  import { chatFocus } from '$lib/chat-ui.svelte';

  let { app, today, guides = [], onclose, onchanged }: { app: ApplicationLine; guides?: number[]; today: string; onclose: () => void; onchanged: () => void } = $props();
  // The path goes through resolve(); only the query is added after it.
  // eslint-disable-next-line svelte/no-navigation-without-resolve
  const openGuide = () => void goto(`${resolve('/applications/guide')}?id=${app.id}${orMake(app.id, guides)}`);

  let detail = $state<ApplicationDetail | null>(null);
  let error = $state('');
  let fixing = $state(false);
  let title = $state('');
  const openMail = new SvelteSet<number>();
  const now = new Date();

  async function loadDetail(id: number) {
    try {
      const r = await commands.applicationDetail(id);
      if (r.status === 'ok') detail = r.data;
      else error = plainError(r.error).text;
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
      error = plainError(r.error ?? '').text;
      return;
    }
    onchanged();
    void loadDetail(app.id);
    if (closeAfter) onclose();
  }
  const open = (url: string) => void commands.openPosting(url);
  const gmail = $derived(detail?.emails.findLast((m) => m.open_url) ?? null);
  const focus = $derived(applicationFocus(app, detail?.emails ?? [], detail?.documents ?? []));
  // While the sheet is open the chat panel is about this application.
  $effect(() => {
    chatFocus.text = focus;
    return () => {
      chatFocus.text = '';
    };
  });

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

<TbSheet title={cardTitle(app)} sub={`${app.company ?? 'Company not listed'} · ${statusLabel(app.status)}`} icon="kanban" onclose={onclose} testid="application-sheet">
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

      {#if wantsGuide(app, guides)}
        <p>Who you will meet, likely questions and what to ask: <button class="link" onclick={openGuide}>{guides.includes(app.id) ? 'Open the guide' : 'Make the guide'}</button></p>
      {/if}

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
          <input aria-label={`Job title at ${app.company ?? 'the company'}`} placeholder="What was the job title? Press Enter to keep it" bind:value={title} required />
          <button type="button" class="ghost" onclick={() => (fixing = false)}>Cancel</button>
        </form>
      {/if}
  </div>
  {#snippet footer()}
    <span class="foot">
    <label class="move">Move to
      <select aria-label={`Status of ${applicationName(app)}`} value={app.status} onchange={(e) => run(commands.setApplicationStatus(app.id, e.currentTarget.value))}>
        {#each statuses as st (st.value)}<option value={st.value}>{st.label}</option>{/each}
      </select>
    </label>
    <span class="spacer"></span>
    {#if gmail?.open_url}<button class="ghost" onclick={() => open(gmail.open_url!)}>Open email</button>{/if}
    <button class="ghost" onclick={() => { title = hasNoRole(app) ? '' : app.title; fixing = true; }}>Fix job title</button>
    {#if needsConfirm(app)}<button onclick={() => run(commands.confirmFoundJob(app.id))}>Looks right</button>{/if}
    {#if app.origin === 'email'}<button class="ghost" title="This is a recruiter or search firm, not a job. It goes to Network." onclick={() => run(commands.moveFoundJobToNetwork(app.id), true)}>Move to Network</button>{/if}
    {#if app.origin === 'email'}<button class="ghost danger" onclick={() => run(commands.dismissFoundJob(app.id), true)}>Not a job</button>{/if}
  </span>
  {/snippet}
</TbSheet>

<style>
  .foot { display: flex; gap: 8px; align-items: center; flex-wrap: wrap; width: 100%; }
  .details { display: flex; flex-direction: column; gap: 16px; }
  h3 { margin: 0 0 6px; font-size: 13px; display: flex; gap: 6px; align-items: baseline; }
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
  .move { margin-right: auto; display: flex; gap: 6px; align-items: center; font-size: 12.5px; color: var(--muted); }
  .danger { color: var(--danger); }
  b { color: var(--ink); font-weight: 500; }
</style>
