<script lang="ts">
  import { resolve } from '$app/paths';
  import { onDestroy, onMount } from 'svelte';
  import { commands, type BatchLine, type BatchView } from '$lib/bindings';
  import { Autosave } from '$lib/autosave.svelte';
  import { GROUPS, inGroup, isTick, lineNote, openQuestions, picked, pickedText, readyIds, sendingNote } from '$lib/batch';
  import { plainError } from '$lib/errors';
  import ChatLayout from '$lib/components/ChatLayout.svelte';
  import EmptyState from '$lib/components/EmptyState.svelte';
  import SaveStatus from '$lib/components/SaveStatus.svelte';
  import TbSheet from '$lib/turtlebox/TbSheet.svelte';

  const REFRESH_MS = 3000;
  /** Sent ones are kept in Applications; this page shows the latest. */
  const SENT_SHOWN = 20;

  let view = $state<BatchView | null>(null);
  let loaded = $state(false);
  let error = $state('');
  let busy = $state(false);
  let openId = $state<number | null>(null);
  /** Answers typed and not kept yet, by place in the open job's questions. */
  let edits = $state<Record<number, string>>({});
  let perDay = $state('');
  let companyDays = $state('');
  let timer: number | undefined;

  const items = $derived(view?.items ?? []);
  const open = $derived(items.find((i) => i.id === openId) ?? null);
  const ready = $derived(readyIds(items));
  const going = $derived(view ? sendingNote(view) : '');

  async function load() {
    try {
      const r = await commands.batchView();
      if (r.status !== 'ok') {
        error = plainError(r.error).text;
        return;
      }
      view = r.data;
      if (limits.state === 'idle' || limits.state === 'saved') {
        perDay = String(r.data.per_day);
        companyDays = String(r.data.company_days);
      }
    } catch (e) {
      error = `Running outside the desktop app: ${String(e)}`;
    } finally {
      loaded = true;
    }
  }
  onMount(() => {
    void load();
    timer = window.setInterval(() => void load(), REFRESH_MS);
  });
  onDestroy(() => {
    window.clearInterval(timer);
    void answers.flush();
    void limits.flush();
  });

  type Result = { status: 'ok'; data: unknown } | { status: 'error'; error: string };
  /** Run one action, show what went wrong, and show the batch as it is now. */
  async function run(action: () => Promise<Result>): Promise<boolean> {
    if (busy) return false;
    busy = true;
    error = '';
    try {
      const r = await action();
      if (r.status !== 'ok') error = plainError(r.error).text;
      return r.status === 'ok';
    } finally {
      busy = false;
      await load();
    }
  }

  const answers = new Autosave(async () => {
    const id = openId;
    if (id === null) return null;
    for (const [at, answer] of Object.entries(edits)) {
      const r = await commands.batchAnswer(id, Number(at), answer);
      if (r.status !== 'ok') return plainError(r.error).text;
      await load();
      if (edits[Number(at)] === answer) delete edits[Number(at)];
    }
    return null;
  });
  function answer(at: number, value: string) {
    edits[at] = value;
    answers.touch();
  }
  const limits = new Autosave(async () => {
    const [a, b] = [Number(perDay), Number(companyDays)];
    if (perDay.trim() === '' || companyDays.trim() === '' || !Number.isInteger(a) || !Number.isInteger(b) || a < 0 || b < 0) return 'Type whole numbers.';
    const r = await commands.batchSetLimits(a, b);
    return r.status === 'ok' ? null : plainError(r.error).text;
  });

  async function show(i: BatchLine) {
    await close();
    openId = i.id;
  }
  async function close() {
    await answers.flush();
    if (answers.state === 'error') return;
    openId = null;
    edits = {};
    answers.reset();
  }
  async function approve(ids: number[]) {
    await answers.flush();
    if (answers.state === 'error') return;
    if (await run(() => commands.batchApprove(ids))) await close();
  }
  async function remove(id: number) {
    if (openId === id) {
      openId = null;
      edits = {};
      answers.reset();
    }
    await run(() => commands.batchRemove(id));
  }
</script>

<ChatLayout>
{#snippet bar()}
  <span class="label">Batch</span>
  <span class="spacer"></span>
  <a class="btn" href={resolve('/jobs')}>Back to Jobs</a>
  {#if view}
    <button class="ghost" disabled={busy} aria-busy={busy} onclick={() => run(() => commands.batchSetPaused(!view!.paused))}>{view.paused ? 'Resume sending' : 'Pause sending'}</button>
    <button class="primary" disabled={busy || ready.length === 0} aria-busy={busy} title={ready.length === 0 ? 'Nothing is ready yet. Open the ones under To check first.' : 'All that are complete and have nothing to double-check'} onclick={() => approve(ready)}>{ready.length === 0 ? 'Approve and send' : `Approve and send ${ready.length}`}</button>
  {/if}
{/snippet}

<p class="note lede">Apply to many jobs with one approval. CeeVee writes a resume and cover letter for each job, reads its form and drafts the answers. You read what would be sent and approve it, and CeeVee sends it.</p>
{#if error}<p role="alert">{error}</p>{/if}

{#if loaded && view && items.length === 0}
  <EmptyState title="The batch is empty">
    <p>Go to <a href={resolve('/jobs')}>Jobs</a>, tick the ones you want and choose Add to batch. Nothing is sent until you approve it here.</p>
  </EmptyState>
{/if}

{#each GROUPS as g (g.group)}
  {@const lines = inGroup(items, g.group)}
  {#if lines.length > 0}
    <section aria-label={g.label}>
      <header class="head"><span class="label">{g.label} · {lines.length}</span><span class="note">{g.group === 'going' ? going : g.note}</span></header>
      <ul class="list">
        {#each g.group === 'sent' ? lines.slice(-SENT_SHOWN).reverse() : lines as i (i.id)}
          <li>
            <div class="text">
              <b>{i.title}</b>
              <span class="note">{i.company || 'Company not listed'}</span>
              {#if lineNote(i)}<span class="note" class:warn={g.group === 'needs' || openQuestions(i).length > 0}>{lineNote(i)}</span>{/if}
            </div>
            <div class="actions">
              {#if g.group === 'review' || i.state === 'approved'}
                <button aria-label="Read {i.title} at {i.company}" onclick={() => show(i)}>{openQuestions(i).length > 0 ? 'Answer' : 'Read'}</button>
              {:else if g.group === 'needs'}
                <button class="ghost" onclick={() => commands.openPosting(i.url)}>Open posting</button>
                <button class="ghost" disabled={busy} aria-busy={busy} onclick={() => run(() => commands.batchMarkSent(i.id))}>{i.maybe_sent ? 'It went through' : 'I sent it myself'}</button>
                <button class="ghost" disabled={busy} aria-busy={busy} onclick={() => run(() => commands.batchRetry(i.id))}>{i.maybe_sent ? 'It did not, start again' : 'Try again'}</button>
              {/if}
              {#if i.state !== 'sending' && i.state !== 'sent' && !i.maybe_sent}
                <button class="ghost" disabled={busy} aria-busy={busy} aria-label="Remove {i.title} at {i.company} from the batch" onclick={() => remove(i.id)}>Remove</button>
              {/if}
            </div>
          </li>
        {/each}
      </ul>
    </section>
  {/if}
{/each}

{#if view}
  <section aria-label="Limits">
    <header class="head"><span class="label">Limits</span><SaveStatus save={limits} /></header>
    <div class="limits">
      <label>Applications a day <input type="number" min="1" max="50" bind:value={() => perDay, (v) => (perDay = String(v ?? ''))} oninput={() => limits.touch()} /></label>
      <label>Days before applying to the same company again <input type="number" min="0" max="365" bind:value={() => companyDays, (v) => (companyDays = String(v ?? ''))} oninput={() => limits.touch()} /></label>
    </div>
  </section>
{/if}

{#if open}
  <TbSheet title={open.title} sub={open.company || 'Company not listed'} icon="briefcase" saveState={answers.state === 'pending' ? 'draft' : answers.state} error={answers.error} onretry={() => void answers.retry()} onclose={() => void close()} testid="batch-sheet">
    {#if open.note}<p class="warn" role="status">{open.note}.</p>{/if}
    <div class="docs">
      {#each open.documents as d (d.id)}
        {#if d.cover_letter}
          <details><summary>Cover letter: read it</summary><p class="letter">{d.text}</p></details>
        {:else}
          <span>{d.title}</span>
        {/if}
      {/each}
      {#if open.documents.some((d) => d.cover_letter) === false}<span class="note">No cover letter is attached.</span>{/if}
      {#if open.questions.some((q) => q.agreement)}<span class="note">Some questions ask you to agree to something. Anything they link to is on the posting. <button class="link" onclick={() => commands.openPosting(open.url)}>Open posting</button></span>{/if}
      <a href={resolve('/documents')}>Read or change them in Documents</a>
    </div>
    <p class="note">These are the questions on the form. Your name and contact details are filled in from your Profile.</p>
    {#each open.questions as q, at (at)}
      {@const value = edits[at] ?? q.answer}
      <div class="q" class:open={q.required && value.trim() === ''}>
        {#if isTick(q)}
          <label class="tick"><input type="checkbox" checked={value !== ''} onchange={(e) => answer(at, e.currentTarget.checked ? 'yes' : '')} /> <span>{q.label}</span></label>
        {:else if q.several}
          <fieldset>
            <legend>{q.label}</legend>
            <div class="several">
              {#each q.options as o, n (n)}
                <label class="tick"><input type="checkbox" checked={picked(value).includes(o)} onchange={(e) => answer(at, pickedText(q, value, o, e.currentTarget.checked))} /> <span>{o}</span></label>
              {/each}
            </div>
          </fieldset>
        {:else if q.options.length > 0}
          <label>{q.label}
            <select {value} onchange={(e) => answer(at, e.currentTarget.value)}>
              <option value="">Choose…</option>
              {#each q.options as o, n (n)}<option value={o}>{o}</option>{/each}
            </select>
          </label>
        {:else}
          <label>{q.label}
            <textarea rows={value.length > 90 ? 6 : 2} {value} oninput={(e) => answer(at, e.currentTarget.value)}></textarea>
          </label>
        {/if}
        <span class="note">
          {[q.required ? 'Required' : 'Optional', q.several ? 'tick all that fit' : '', q.agreement ? 'only you can agree to this' : '', q.drafted && edits[at] === undefined ? 'written by CeeVee' : ''].filter(Boolean).join(' · ')}
        </span>
        {#if q.unsupported.length > 0 && edits[at] === undefined}<span class="warn">Not in your profile, so check it: {q.unsupported.join(', ')}</span>{/if}
      </div>
    {/each}
    {#if open.state === 'approved'}<p class="note">You approved this one. Changing an answer takes the approval back.</p>{/if}
    {#snippet footer()}
      {#if open.state === 'review'}
        <button class="primary" disabled={busy || openQuestions(open).length > 0} aria-busy={busy} title={openQuestions(open).length > 0 ? 'Answer the required questions first' : ''} onclick={() => approve([open.id])}>Approve and send</button>
      {/if}
      <button class="link danger" onclick={() => remove(open.id)}>Remove from the batch</button>
    {/snippet}
  </TbSheet>
{/if}
</ChatLayout>

<style>
  .spacer { flex: 1; }
  .lede { max-width: 70ch; margin: 0; }
  .btn { display: inline-flex; align-items: center; height: 30px; padding: 0 10px; border: 0; box-shadow: var(--sheen), var(--elev-1); border-radius: 10px; color: var(--ink); text-decoration: none; font-size: 12.5px; white-space: nowrap; }
  section { display: flex; flex-direction: column; gap: 8px; }
  .head { display: flex; align-items: baseline; gap: 12px; flex-wrap: wrap; margin-top: 8px; }
  .list { list-style: none; margin: 0; padding: 0; box-shadow: var(--sheen), var(--elev-1); border-radius: 14px; background: var(--surface); }
  .list li { display: flex; align-items: center; justify-content: space-between; gap: 16px; padding: 8px 12px; }
  .list li + li { box-shadow: 0 -1px 0 color-mix(in srgb, var(--grid) 70%, transparent); }
  .text { display: flex; flex-direction: column; gap: 2px; min-width: 0; }
  .actions { display: flex; gap: 4px; flex-shrink: 0; flex-wrap: wrap; justify-content: flex-end; }
  .warn { color: var(--warn, var(--accent)); font-size: 12.5px; margin: 0; }
  b { color: var(--ink); font-weight: 500; }
  .limits { display: flex; gap: 24px; flex-wrap: wrap; }
  .limits label { display: flex; align-items: center; gap: 8px; font-size: 12.5px; }
  .limits input { width: 72px; }
  .docs { display: flex; flex-direction: column; gap: 6px; font-size: 12.5px; }
  .letter { white-space: pre-wrap; margin: 8px 0; }
  .q { display: flex; flex-direction: column; gap: 4px; padding-left: 8px; }
  .q.open { box-shadow: -3px 0 0 var(--accent); }
  .q label { display: flex; flex-direction: column; gap: 4px; font-size: 12.5px; color: var(--ink); }
  .q .tick { flex-direction: row; align-items: flex-start; gap: 8px; }
  .q fieldset { border: 0; margin: 0; padding: 0; min-width: 0; }
  .q legend { font-size: 12.5px; color: var(--ink); padding: 0 0 4px; }
  .several { display: flex; flex-direction: column; gap: 6px; max-height: 220px; overflow-y: auto; }
  .q textarea { font: inherit; background: var(--paper); color: var(--ink); border: 0; box-shadow: var(--sheen), var(--elev-1); border-radius: 10px; padding: 8px 12px; }
</style>
