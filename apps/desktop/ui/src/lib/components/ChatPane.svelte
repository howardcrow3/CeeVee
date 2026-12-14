<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { listen, type UnlistenFn } from '@tauri-apps/api/event';
  import { resolve } from '$app/paths';
  import { commands } from '$lib/bindings';
  import { goto } from '$app/navigation';
  import { handoff } from '$lib/formchat-handoff.svelte';
  import { actionNotes, buildPrompt, jobLinkIn, wantsAction, wantsNewApplication, wantsNewJobType, focusLine, loadChatContext, contextChip, contextSummary, friendlyError, stripThink, suggestions, type ChatContext, type Turn } from '$lib/chat';
  import { openSettings } from '$lib/settings-ui.svelte';
  import ModelSetup from './ModelSetup.svelte';
  import { ai, loadAi, loadLastAnswer } from '$lib/ai-ui.svelte';
  import { answerNote, engineLabel, usesCloud } from '$lib/ai';
  import { firstSteps, hasOwnResume, needsFirstSteps } from '$lib/first-steps';
  import { opening } from '$lib/first-steps-open.svelte';

  let { focus = '', compact = false }: { focus?: string; compact?: boolean } = $props();
  let context = $state<ChatContext>({ jobs: [], applications: [], jobTypes: [], waiting: 0 });
  let turns = $state<(Turn & { needsModel?: boolean; notes?: string[]; source?: string })[]>([]);
  let settings = $derived(ai.view?.settings ?? null);
  let cloudChat = $derived(settings ? usesCloud(settings, 'chat') : false);
  let draft = $state('');
  let thinking = $state(false);
  /** The answer so far while it is being written. */
  let streaming = $state('');
  let list: HTMLDivElement | undefined = $state();
  /** On the empty home page the box sits at the top; once the talk starts it moves to the bottom. */
  let atTop = $derived(!compact && turns.length === 0 && !thinking);
  let hasResume = $state(false);
  /** Until the facts load, show nothing rather than flash the steps at someone who is set up. */
  let loaded = $state(false);
  let facts = $derived({ hasResume, jobTypes: context.jobTypes.length, jobs: context.jobs.length });
  /** A new person sees the steps first, as buttons, with the chat box below them. */
  let showSteps = $derived(atTop && loaded && needsFirstSteps(facts));
  let steps = $derived(firstSteps(facts));

  onMount(async () => {
    if (!ai.view) loadAi();
    const [c, d] = await Promise.all([loadChatContext(), commands.listDocuments().catch(() => null)]);
    context = c;
    hasResume = d?.status === 'ok' ? hasOwnResume(d.data) : false;
    loaded = true;
  });

  /** Where the last answer came from: a receipt for the cloud, or why it fell back. */
  async function source(): Promise<string | undefined> {
    return answerNote(await loadLastAnswer()) || undefined;
  }

  async function send(text: string) {
    const message = text.trim();
    if (message === '' || thinking) return;
    const history = turns.map(({ role, text: t }) => ({ role, text: t }));
    turns = [...turns, { role: 'user', text: message }];
    draft = '';
    thinking = true;
    await tick();
    list?.scrollTo({ top: list.scrollHeight });
    streaming = '';
    const id = `chat-${Date.now()}-${Math.random().toString(36).slice(2)}`;
    let unlisten: UnlistenFn | undefined;
    try {
      unlisten = await listen<{ id: string; text: string }>('chat-token', (e) => {
        if (e.payload.id === id) {
          streaming = stripThink(streaming + e.payload.text);
          list?.scrollTo({ top: list.scrollHeight });
        }
      });
    } catch {
      // Outside the desktop app there is no stream; the whole answer arrives at the end.
    }
    try {
      const jobLink = jobLinkIn(message);
      if (jobLink) {
        handoff.form = 'add_job';
        handoff.message = jobLink;
        turns = [...turns, { role: 'assistant', text: 'I will read that link and fill in the job on the Jobs page, where you can check it and change anything before it is added.' }];
        await goto(resolve('/jobs'));
        return;
      }
      if (wantsNewApplication(message)) {
        handoff.form = 'application';
        handoff.message = message;
        turns = [...turns, { role: 'assistant', text: 'I will fill that in on the Applications page, where you can check it and change anything before it is added.' }];
        await goto(resolve('/applications'));
        return;
      }
      if (wantsNewJobType(message)) {
        // A new job type is filled in on its form, so the person can check it before it is saved.
        handoff.form = 'job_type';
        handoff.message = message;
        turns = [...turns, { role: 'assistant', text: 'I will fill that in on the Job types page, where you can check it and change anything before it is saved.' }];
        await goto(resolve('/job-types'));
        return;
      }
      if (wantsAction(message)) {
        const a = await commands.chatAct(message);
        if (a.status === 'ok') {
          turns = [...turns, { role: 'assistant', text: a.data.reply, notes: actionNotes(a.data.did, a.data.waiting), source: await source() }];
          context = await loadChatContext();
          return;
        }
        const f = friendlyError(a.error);
        turns = [...turns, { role: 'assistant', text: f.text, needsModel: f.needsModel }];
        return;
      }
      const r = await commands.askModel(buildPrompt(contextSummary(context) + focusLine(focus), history, message), id);
      if (r.status === 'ok') turns = [...turns, { role: 'assistant', text: stripThink(r.data) || 'I have nothing to add.', source: await source() }];
      else {
        const f = friendlyError(r.error);
        turns = [...turns, { role: 'assistant', text: f.text, needsModel: f.needsModel }];
      }
    } catch (e) {
      turns = [...turns, { role: 'assistant', text: `Running outside the desktop app: ${String(e)}` }];
    } finally {
      unlisten?.();
      streaming = '';
      thinking = false;
      await tick();
      list?.scrollTo({ top: list.scrollHeight });
    }
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === 'Enter' && !e.shiftKey) {
      e.preventDefault();
      send(draft);
    }
  }
</script>

{#snippet composerBox()}
<div class="composer">
  <textarea aria-label="Message CeeVee" rows="2" placeholder={focus ? 'Ask about this' : 'Ask about your jobs and applications'} bind:value={draft} onkeydown={onKey}></textarea>
  <div class="bar">
    <span class="note">{contextChip(context)}. Conversations are not saved yet.</span>
    <button type="button" class="engine" title="Change where AI runs" onclick={() => openSettings('ai')}><span class="dot" class:on={cloudChat}></span>{engineLabel(settings)}</button>
    <button onclick={() => send(draft)} disabled={thinking || draft.trim() === ''} aria-busy={thinking}>Send</button>
  </div>
</div>
{#if !(cloudChat && ai.view?.licensed)}<ModelSetup />{/if}
{/snippet}

<div class="chat" class:compact class:top={atTop}>
  {#if !compact}<span class="label">Chat</span>{/if}
  {#if showSteps}
    <section class="start" aria-labelledby="start-title">
      <h1 id="start-title">Start your job search</h1>
      <p class="lede">Two steps, then CeeVee finds and scores jobs for you.</p>
      {#if context.waiting > 0}
        <p><span class="dot on"></span>{context.waiting} {context.waiting === 1 ? 'item is' : 'items are'} waiting for your approval. <a href={resolve('/applications')}>See them</a></p>
      {/if}
      <ol class="steps">
        {#each steps as s, i (s.id)}
          <li class="step" data-state={s.state}>
            <span class="num" aria-hidden="true">{s.state === 'done' ? '✓' : i + 1}</span>
            <div class="text">
              <h2>{s.title}{#if s.state === 'done'}<span class="sr-only"> (done)</span>{/if}</h2>
              <p class="note">{s.why}</p>
            </div>
            {#if s.action}
              {@const a = s.action}
              <a class="button" class:ghost={s.state !== 'current'} href={resolve(a.path)} onclick={() => (opening.form = a.opens ?? '')}>{a.label}</a>
            {/if}
          </li>
        {/each}
      </ol>
      <p class="note">Prefer a guided setup? <a href={resolve('/welcome')}>Walk me through it</a>.</p>
    </section>
    <span class="label or">Or ask CeeVee anything</span>
  {/if}
  {#if atTop}{@render composerBox()}{/if}
  <div class="scroll" bind:this={list}>
    {#if turns.length === 0}
      <div class="hello">
        {#if !showSteps}
          <h1>What would you like to do?</h1>
          {#if context.waiting > 0}
            <p><span class="dot on"></span>{context.waiting} {context.waiting === 1 ? 'item is' : 'items are'} waiting for your approval. <a href={resolve('/applications')}>See them</a></p>
          {/if}
        {/if}
        <div class="chips">
          {#each suggestions(context) as s (s)}
            <button class="chip" onclick={() => send(s)}>{s}</button>
          {/each}
        </div>
      </div>
    {:else}
      <ol class="turns" aria-live="polite">
        {#each turns as t, i (i)}
          <li class={t.role}>
            <span class="who">{t.role === 'user' ? 'You' : 'CeeVee'}</span>
            <p>{t.text}</p>
            {#if t.notes}{#each t.notes as n (n)}<span class="note">{n}</span>{/each}{/if}
            {#if t.source}<span class="note source">{t.source}</span>{/if}
            {#if t.needsModel}<button class="link" onclick={() => openSettings('ai')}>Download it in Settings</button>{/if}
          </li>
        {/each}
        {#if thinking}
          <li class="assistant" aria-busy="true">
            <span class="who">CeeVee</span>
            {#if streaming}<p>{streaming}</p>
            {:else}<p class="note"><span class="tb-dots" aria-hidden="true"><i></i><i></i><i></i></span> <span class="sr-only">Thinking</span></p>{/if}
          </li>
        {/if}
      </ol>
    {/if}
  </div>
  {#if !atTop}{@render composerBox()}{/if}
</div>

<style>
  .chat { display: flex; flex-direction: column; height: calc(100vh - 48px); min-height: 360px; gap: 12px; }
  .chat.top { height: auto; min-height: 0; }
  .chat.top .scroll { flex: none; overflow: visible; }
  .chat.compact { height: calc(100vh - 120px); gap: 8px; }
  .compact .hello { margin-top: 24px; }
  .compact .turns p { max-width: 100%; }
  .scroll { flex: 1; overflow-y: auto; min-height: 0; }
  .hello { max-width: 720px; margin: 16px auto 0; display: flex; flex-direction: column; gap: 12px; }
  .hello h1 { margin: 0; }
  .hello p { margin: 0; }
  .chips { display: flex; flex-wrap: wrap; gap: 6px; }
  .chip { height: 22px; padding: 0 10px; border-radius: var(--r-pill); background: var(--surface); color: var(--body); border: 1px solid var(--line); font-size: 12px; }
  .chip:hover:not(:disabled) { background: var(--hover); color: var(--ink); }
  .turns { list-style: none; margin: 0 auto; padding: 0; max-width: 720px; display: flex; flex-direction: column; gap: 12px; }
  .turns li { display: flex; flex-direction: column; gap: 2px; align-items: flex-start; }
  .turns li.user { align-items: flex-end; }
  .turns p { margin: 0; white-space: pre-wrap; padding: 8px 12px; border-radius: var(--r-md); border: 1px solid var(--line); background: var(--surface); max-width: 90%; }
  .turns li.user p { background: var(--selected); }
  .who { font-size: 11px; color: var(--muted); padding: 0 4px; }
  .composer { max-width: 720px; width: 100%; margin: 0 auto; display: flex; flex-direction: column; gap: 6px; border: 1px solid var(--border-control); border-radius: var(--r-md); background: var(--surface); padding: 8px; }
  .composer textarea { border: 0; background: transparent; resize: none; padding: 4px; font: inherit; color: var(--ink); width: 100%; box-sizing: border-box; }
  .composer textarea:focus { outline: none; }
  .composer:focus-within { outline: 2px solid var(--focus-ring); outline-offset: 2px; }
  .bar { display: flex; align-items: center; justify-content: space-between; gap: 8px; }
  .bar .note { flex: 1; min-width: 0; }
  .engine { background: var(--paper); color: var(--body); border: 1px solid var(--line); border-radius: var(--r-pill); font-weight: 400; font-size: 12px; white-space: nowrap; }
  .engine .dot { margin-right: 6px; }
  .engine:hover:not(:disabled) { background: var(--hover); border-color: var(--line); color: var(--ink); }
  .source { font-size: 11.5px; padding: 0 4px; }
  .start { max-width: 720px; width: 100%; margin: 8px auto 4px; display: flex; flex-direction: column; gap: 12px; }
  .start h1, .start p { margin: 0; }
  .lede { color: var(--body); font-size: 15px; }
  .steps { list-style: none; margin: 4px 0 0; padding: 0; display: flex; flex-direction: column; gap: 8px; }
  .step { display: flex; align-items: center; gap: 14px; padding: 14px 16px; border: 1px solid var(--line); border-radius: var(--r-md); background: var(--surface); }
  .step[data-state='current'] { border-color: var(--accent); box-shadow: 0 0 0 1px var(--accent); }
  .step[data-state='todo'] { opacity: 0.65; }
  .step .text { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; }
  .step h2 { margin: 0; font-size: 15px; }
  .num { flex: none; display: inline-flex; align-items: center; justify-content: center; width: 28px; height: 28px; border-radius: 50%; border: 1px solid var(--border-control); font-size: 13px; font-weight: 600; color: var(--ink); }
  .step[data-state='current'] .num { background: var(--accent); border-color: var(--accent); color: var(--on-accent); }
  .step[data-state='done'] .num { background: var(--selected); }
  .step .button { flex: none; white-space: nowrap; text-decoration: none; }
  .or { max-width: 720px; width: 100%; margin: 12px auto 0; }
</style>
