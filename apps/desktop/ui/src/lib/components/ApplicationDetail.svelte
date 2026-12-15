<script lang="ts">
  /* global HTMLDialogElement */
  // The full picture behind an application card: role, company, dates, the emails it came from and
  // its status history, with the same actions as the card (move, fix the title, remove, open the email).
  import { commands, type ApplicationDetail_Serialize as ApplicationDetail, type ApplicationLine } from '$lib/bindings';
  import { agoText, applicationName, cardTitle, fullDateText, hasNoRole, needsConfirm, nextStep, sourceText, starsText, statusLabel, statuses, stepText } from '$lib/applications';

  let { app, today, onclose, onchanged }: { app: ApplicationLine; today: string; onclose: () => void; onchanged: () => void } = $props();

  let dialog: HTMLDialogElement | undefined = $state();
  let detail = $state<ApplicationDetail | null>(null);
  let error = $state('');
  let fixing = $state(false);
  let title = $state('');
  const now = new Date();

  $effect(() => {
    if (dialog && !dialog.open) dialog.showModal();
  });

  $effect(() => {
    const id = app.id;
    detail = null;
    void (async () => {
      try {
        const r = await commands.applicationDetail(id);
        if (r.status === 'ok') detail = r.data;
        else error = r.error;
      } catch (e) {
        error = String(e);
      }
    })();
  });

  async function run(p: Promise<{ status: string; error?: string }>, closeAfter = false) {
    error = '';
    const r = await p;
    if (r.status !== 'ok') {
      error = r.error ?? 'That did not work.';
      return;
    }
    onchanged();
    if (closeAfter) onclose();
  }
  const open = (url: string) => void commands.openPosting(url);
  const emailOf = (d: ApplicationDetail | null) => d?.emails.find((m) => m.open_url) ?? null;
</script>

<dialog bind:this={dialog} onclose={onclose} onclick={(e) => { if (e.target === dialog) onclose(); }} aria-labelledby="ad-title">
  <header>
    <div>
      <h2 id="ad-title" class:unknown={hasNoRole(app)}>{cardTitle(app)}</h2>
      <p class="note">{app.company ?? 'Company not listed'} · <span class="badge">{statusLabel(app.status)}</span></p>
    </div>
    <button class="ghost" onclick={onclose} aria-label="Close">✕</button>
  </header>

  {#if error}<p role="alert">{error}</p>{/if}
  {#if needsConfirm(app)}
    <p class="found">CeeVee found this in your email and is not sure it is a real job. Check the email below, then keep it or mark it as not a job.</p>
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
    {#if app.url}<dt>Posting</dt><dd><button class="link" onclick={() => open(app.url!)}>{app.url}</button></dd>{/if}
  </dl>

  <section aria-label="Emails">
    <h3>Emails {#if detail}<span class="note">{detail.emails.length}</span>{/if}</h3>
    {#if !detail}<p class="note">Loading…</p>
    {:else if detail.emails.length === 0}<p class="note">No emails are linked to this application.</p>
    {:else}
      <ul>
        {#each detail.emails as m (m.subject + (m.received_at ?? ''))}
          <li>
            <b>{m.subject || '(no subject)'}</b>
            <span class="note">{m.from}{#if m.received_at} · {fullDateText(m.received_at)}{/if}</span>
            {#if m.summary}<span>{m.summary}</span>{/if}
            {#if m.excerpt}<span class="note excerpt">{m.excerpt}</span>{/if}
            {#if m.open_url}<button class="link" onclick={() => open(m.open_url!)}>Open in Gmail</button>{/if}
          </li>
        {/each}
      </ul>
    {/if}
  </section>

  <section aria-label="Status history">
    <h3>History</h3>
    {#if detail}
      <ol>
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

  <footer>
    <label class="move">Move to
      <select aria-label={`Status of ${applicationName(app)}`} value={app.status} onchange={(e) => run(commands.setApplicationStatus(app.id, e.currentTarget.value))}>
        {#each statuses as st (st.value)}<option value={st.value}>{st.label}</option>{/each}
      </select>
    </label>
    <span class="spacer"></span>
    {#if emailOf(detail)}<button class="ghost" onclick={() => open(emailOf(detail)!.open_url!)}>Open email</button>{/if}
    <button class="ghost" onclick={() => { title = hasNoRole(app) ? '' : app.title; fixing = true; }}>Fix job title</button>
    {#if needsConfirm(app)}<button onclick={() => run(commands.confirmFoundJob(app.id))}>Looks right</button>{/if}
    {#if app.origin === 'email'}<button class="ghost danger" onclick={() => run(commands.dismissFoundJob(app.id), true)}>Not a job</button>{/if}
  </footer>
</dialog>

<style>
  dialog { width: min(620px, calc(100vw - 32px)); max-height: calc(100vh - 48px); border: 1px solid var(--line); background: var(--paper); color: var(--body);
    padding: 20px 24px; border-radius: var(--r-lg); box-shadow: var(--shadow-pop); }
  dialog[open] { display: flex; flex-direction: column; gap: 12px; overflow-y: auto; }
  dialog::backdrop { background: rgb(28 28 28 / 0.45); }
  header { display: flex; justify-content: space-between; gap: 12px; align-items: flex-start; }
  h2 { margin: 0; font-size: 17px; color: var(--ink); }
  h3 { margin: 0 0 6px; font-size: 13px; display: flex; gap: 6px; align-items: baseline; }
  .unknown { color: var(--muted); font-style: italic; }
  .note { font-size: 12.5px; color: var(--muted); margin: 0; }
  .found { margin: 0; font-size: 13px; color: var(--ink); background: var(--accent-soft); border-radius: var(--r-sm); padding: 6px 10px; }
  dl { display: grid; grid-template-columns: max-content 1fr; gap: 4px 16px; margin: 0; font-size: 13px; }
  dt { color: var(--muted); }
  dd { margin: 0; overflow-wrap: anywhere; }
  ul, ol { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 8px; font-size: 13px; }
  ul li { display: flex; flex-direction: column; gap: 2px; border: 1px solid var(--line); border-radius: var(--r-sm); padding: 8px; background: var(--surface); }
  .excerpt { white-space: pre-wrap; }
  .link { background: none; border: 0; padding: 0; height: auto; color: inherit; text-decoration: underline; cursor: pointer; font: inherit; text-align: left; }
  .fix { display: flex; gap: 6px; flex-wrap: wrap; }
  .fix input { flex: 1; min-width: 160px; }
  footer { display: flex; gap: 8px; align-items: center; flex-wrap: wrap; }
  .spacer { flex: 1; }
  .move { display: flex; gap: 6px; align-items: center; font-size: 12.5px; color: var(--muted); }
  .danger { color: var(--danger); }
  b { color: var(--ink); font-weight: 500; }
</style>
