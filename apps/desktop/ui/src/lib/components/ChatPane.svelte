<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { listen, type UnlistenFn } from '@tauri-apps/api/event';
  import { resolve } from '$app/paths';
  import { commands } from '$lib/bindings';
  import { goto } from '$app/navigation';
  import { handoff } from '$lib/formchat-handoff.svelte';
  import { answering } from '$lib/help';
  import { openHelp } from '$lib/help-ui.svelte';
  import { actionNotes, buildPrompt, helpFacts, jobLinkIn, wantsAction, wantsNewApplication, wantsNewJobType, wantsProfileUpdate, profileEntryKind, focusLine, loadChatContext, contextChip, contextSummary, friendlyError, stripThink, suggestions, type ChatContext, type Turn } from '$lib/chat';
  import { openSettings } from '$lib/settings-ui.svelte';
  import { modelDownload as md } from '$lib/downloads.svelte';
  import { ai, loadAi, loadLastAnswer } from '$lib/ai-ui.svelte';
  import { answerNote, engineLabel, usesCloud } from '$lib/ai';
  import { chatForms, formLabels, activeChatForm } from '$lib/chat-forms.svelte';
  import { askForm, recent, type FormTurn } from '$lib/formchat';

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

  // When a page has a form on screen, the panel fills it in. "Ask something else" goes back to the general chat.
  const form = $derived(activeChatForm());
  let elsewhere = $state(false);
  let lastFormId = 0;
  $effect(() => {
    // A different form on screen means the person is filling that one in.
    const id = form?.id ?? 0;
    if (id !== lastFormId) {
      lastFormId = id;
      elsewhere = false;
    }
  });
  const inForm = $derived(!!form && !elsewhere);
  const formTurns = $derived(form ? (chatForms.turns[form.form] ?? [{ from_person: false, text: form.opening ? form.opening() : form.intro }]) : []);
  type FormShown = FormTurn & { needsModel?: boolean };

  async function sendForm(text: string) {
    const f = activeChatForm();
    const message = text.trim();
    if (!f || message === '' || thinking) return;
    const shown = (): FormShown[] => (chatForms.turns[f.form] ?? [{ from_person: false, text: f.opening ? f.opening() : f.intro }]) as FormShown[];
    const history = recent(shown().filter((t) => !t.needsModel).map(({ from_person, text: t }) => ({ from_person, text: t })));
    chatForms.turns[f.form] = [...shown(), { from_person: true, text: message }];
    draft = '';
    thinking = true;
    await tick();
    list?.scrollTo({ top: list.scrollHeight });
    if (f.handle) {
      const said = await f.handle(message).catch((e) => String(e));
      chatForms.turns[f.form] = [...shown(), { from_person: false, text: said }];
      thinking = false;
      await tick();
      list?.scrollTo({ top: list.scrollHeight });
      return;
    }
    const r = await askForm(f.form, f.values(), history, message);
    if ('error' in r) {
      const e = friendlyError(r.error);
      chatForms.turns[f.form] = [...shown(), { from_person: false, text: e.text, needsModel: e.needsModel }];
    } else {
      const said = [r.reply, ...r.notes].filter(Boolean).join(' ') || 'Done.';
      f.onfill(r);
      await tick();
      const next = f.followUp?.(r);
      chatForms.turns[f.form] = [...shown(), { from_person: false, text: next ? `${said} ${next}` : said }];
    }
    thinking = false;
    await tick();
    list?.scrollTo({ top: list.scrollHeight });
  }

  // A message said before the form was on screen (or handed over from the page) goes in as soon as it is.
  $effect(() => {
    const p = chatForms.pending;
    if (p && form && p.id === form.id && restored && !thinking) {
      chatForms.pending = null;
      elsewhere = false;
      void sendForm(p.text);
    }
  });
  /** On the empty home page the box sits at the top; once the talk starts it moves to the bottom. */
  let atTop = $derived(!compact && turns.length === 0 && !thinking && !(activeChatForm() && !elsewhere));

  /** The saved conversation this chat continues. */
  let conversation = $state(1);
  let restored = $state(false);

  onMount(async () => {
    if (!ai.view) loadAi();
    const [ctx, saved] = await Promise.all([loadChatContext(), loadSaved()]);
    context = ctx;
    if (saved && turns.length === 0) {
      conversation = saved.id;
      turns = saved.turns.map((t) => ({ role: t.role === 'user' ? 'user' : 'assistant', text: t.text, notes: t.notes.length ? t.notes : undefined, source: t.source || undefined }));
      await tick();
      list?.scrollTo({ top: list.scrollHeight });
    }
    restored = true;
  });

  async function loadSaved() {
    try {
      const r = await commands.chatHistoryLoad();
      return r.status === 'ok' ? r.data : null;
    } catch {
      return null; // outside the desktop app
    }
  }

  type ShownTurn = Turn & { needsModel?: boolean; notes?: string[]; source?: string };

  /** Show a turn and keep it, so the talk survives leaving the page and restarting the app. */
  function push(turn: ShownTurn, keep = true) {
    turns = [...turns, turn];
    if (keep) void commands.chatHistoryAdd(conversation, turn.role, turn.text, turn.notes ?? [], turn.source ?? '').catch(() => {});
  }

  async function newChat() {
    if (thinking) return;
    try {
      const r = await commands.chatHistoryNew();
      if (r.status === 'ok') conversation = r.data;
    } catch {
      // Outside the desktop app there is nothing saved to start over.
    }
    turns = [];
    draft = '';
  }

  /** Where the last answer came from: a receipt for the cloud, or why it fell back. */
  async function source(): Promise<string | undefined> {
    return answerNote(await loadLastAnswer()) || undefined;
  }

  async function send(text: string) {
    const message = text.trim();
    if (message === '' || thinking || !restored) return;
    if (inForm) return sendForm(message);
    // Error notices are not part of the talk, so the model never sees them.
    const history = turns.filter((t) => !t.needsModel).map(({ role, text: t }) => ({ role, text: t }));
    push({ role: 'user', text: message });
    draft = '';
    thinking = true;
    await tick();
    list?.scrollTo({ top: list.scrollHeight });
    streaming = '';
    let rawStream = '';
    const id = `chat-${Date.now()}-${Math.random().toString(36).slice(2)}`;
    let unlisten: UnlistenFn | undefined;
    try {
      unlisten = await listen<{ id: string; text: string }>('chat-token', (e) => {
        if (e.payload.id === id) {
          // Keep the raw text: trimming the running answer would drop a newline that arrives alone.
          rawStream += e.payload.text;
          streaming = stripThink(rawStream);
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
        push({ role: 'assistant', text: 'I will read that link and fill in the job on the Jobs page, where you can check it and change anything before it is added.' });
        await goto(resolve('/jobs'));
        return;
      }
      if (wantsNewApplication(message)) {
        handoff.form = 'application';
        handoff.message = message;
        push({ role: 'assistant', text: 'I will fill that in on the Applications page, where you can check it and change anything before it is added.' });
        await goto(resolve('/applications'));
        return;
      }
      if (wantsNewJobType(message)) {
        // A new job type is filled in on its form, so the person can check it before it is saved.
        handoff.form = 'job_type';
        handoff.message = message;
        push({ role: 'assistant', text: 'I will fill that in on the Job types page, where you can check it and change anything before it is saved.' });
        await goto(resolve('/job-types'));
        return;
      }
      const entryKind = profileEntryKind(message);
      if (entryKind) {
        // A job or school is filled in on its form on the Profile page, so the person can check it before it is added.
        handoff.form = entryKind === 'job' ? 'profile_job' : 'profile_school';
        handoff.message = message;
        turns = [...turns, { role: 'assistant', text: `I will fill that in as a ${entryKind} on your Profile page, where you can check it and change anything before it is added.` }];
        await goto(resolve('/profile'));
        return;
      }
      if (wantsProfileUpdate(message)) {
        // Profile details are filled in on the Profile page, so the person can check them before they are saved.
        handoff.form = 'profile';
        handoff.message = message;
        turns = [...turns, { role: 'assistant', text: 'I will fill that in on your Profile page, where you can check it and change anything before it is saved.' }];
        await goto(resolve('/profile'));
        return;
      }
      if (wantsAction(message)) {
        const a = await commands.chatAct(message);
        if (a.status === 'ok') {
          push({ role: 'assistant', text: a.data.reply, notes: actionNotes(a.data.did, a.data.waiting), source: await source() });
          context = await loadChatContext();
          return;
        }
        const f = friendlyError(a.error);
        push({ role: 'assistant', text: f.text, needsModel: f.needsModel }, false);
        return;
      }
      const r = await commands.askModel(buildPrompt(contextSummary(context) + focusLine(focus) + helpFacts(message), history, message), id);
      if (r.status === 'ok') push({ role: 'assistant', text: stripThink(r.data) || 'I have nothing to add.', source: await source() });
      else {
        const f = friendlyError(r.error);
        push({ role: 'assistant', text: f.text, needsModel: f.needsModel }, false);
      }
    } catch (e) {
      push({ role: 'assistant', text: `Running outside the desktop app: ${String(e)}` }, false);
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
  <textarea aria-label="Message CeeVee" rows="2" placeholder={inForm && form ? form.placeholder : focus ? 'Ask about this' : 'Ask about your jobs and applications'} bind:value={draft} onkeydown={onKey}></textarea>
  <div class="bar">
    <span class="note">{contextChip(context)}. Conversations are saved on this computer.</span>
    {#if turns.length > 0}<button type="button" class="engine" title="Start a new conversation. This one stays saved." onclick={newChat} disabled={thinking}>New chat</button>{/if}
    <button type="button" class="engine" title="Change where AI runs" onclick={() => openSettings('ai')}><span class="dot" class:on={cloudChat}></span>{engineLabel(settings)}</button>
    <button onclick={() => send(draft)} disabled={thinking || draft.trim() === ''} aria-busy={thinking} title={thinking ? 'CeeVee is answering' : draft.trim() === '' ? 'Type a message first' : ''}>Send</button>
  </div>
</div>
{#if !cloudChat && md.model && !md.model.installed}
  <p class="note" role="status">CeeVee needs additional components to chat. <a href={resolve('/welcome')}>Finish setup</a></p>
{/if}
{/snippet}

<div class="chat" class:compact class:top={atTop}>
  {#if !compact}<span class="label">Chat</span>{/if}
  {#if atTop}{@render composerBox()}{/if}
  {#if form}
    <p class="filling" role="status">
      {#if inForm}Filling in {formLabels[form.form] ?? 'this form'}. Say what it should hold or what to change. <button type="button" class="link" onclick={() => (elsewhere = true)}>Ask something else</button>
      {:else}<button type="button" class="link" onclick={() => (elsewhere = false)}>Fill in {formLabels[form.form] ?? 'this form'} instead</button>{/if}
    </p>
  {/if}
  <div class="scroll" bind:this={list}>
    {#if inForm && form}
      <ol class="turns" aria-live="polite">
        {#each formTurns as t, i (i)}
          <li class={t.from_person ? 'user' : 'assistant'}>
            <span class="who">{t.from_person ? 'You' : 'CeeVee'}</span>
            <p>{t.text}</p>
            {#if (t as { needsModel?: boolean }).needsModel}<button class="link" onclick={() => openSettings('ai')}>Download it in Settings</button>{/if}
          </li>
        {/each}
        {#if thinking}
          <li class="assistant" aria-busy="true">
            <span class="who">CeeVee</span>
            <p class="note"><span class="tb-dots" aria-hidden="true"><i></i><i></i><i></i></span> <span class="sr-only">Thinking</span></p>
          </li>
        {/if}
      </ol>
      {#if form.chips.length && !thinking}
        <div class="chips formchips">
          {#each form.chips as c (c)}<button type="button" class="chip" onclick={() => sendForm(c)}>{c}</button>{/each}
        </div>
      {/if}
    {:else if turns.length === 0}
      <div class="hello">
        <h1>What would you like to do?</h1>
        {#if context.waiting > 0}
          <p><span class="dot on"></span>{context.waiting} {context.waiting === 1 ? 'item is' : 'items are'} waiting for your approval. <a href={resolve('/applications')}>See them</a></p>
        {:else if context.jobTypes.length === 0}
          <p class="note">Let's get you set up, step by step.</p>
          <div><a class="button" href={resolve('/welcome')}>Continue setup</a></div>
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
            {#if t.role === 'assistant' && turns[i - 1]?.role === 'user'}{#each answering(turns[i - 1].text) as a (a.slug)}<button type="button" class="link" onclick={() => openHelp(a.slug)}>Read: {a.title}</button>{/each}{/if}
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
  .chip { height: 22px; padding: 0 10px; border-radius: var(--r-pill); background: var(--surface); color: var(--body); border: 0; box-shadow: var(--sheen), var(--elev-1); font-size: 12px; }
  .chip:hover:not(:disabled) { background: var(--hover); color: var(--ink); }
  .turns { list-style: none; margin: 0 auto; padding: 0; max-width: 720px; display: flex; flex-direction: column; gap: 12px; }
  .turns li { display: flex; flex-direction: column; gap: 2px; align-items: flex-start; }
  .turns li.user { align-items: flex-end; }
  .turns p { margin: 0; white-space: pre-wrap; padding: 8px 12px; border-radius: 14px; border: 0; box-shadow: var(--sheen), var(--elev-1); background: var(--surface); max-width: 90%; }
  .turns li.user p { background: var(--selected); }
  .who { font-size: 11px; color: var(--muted); padding: 0 4px; }
  .composer { max-width: 720px; width: 100%; margin: 0 auto; display: flex; flex-direction: column; gap: 6px; border: 0; box-shadow: var(--sheen), var(--elev-1); border-radius: 14px; background: var(--surface); padding: 8px; }
  .composer textarea { border: 0; background: transparent; resize: none; padding: 4px; font: inherit; color: var(--ink); width: 100%; box-sizing: border-box; }
  .composer textarea:focus { outline: none; }
  .composer:focus-within { outline: 2px solid var(--focus-ring); outline-offset: 2px; }
  .bar { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 8px; }
  .bar .note { flex: 1 1 100%; min-width: 0; }
  .engine { background: var(--paper); color: var(--body); border: 0; box-shadow: var(--sheen), var(--elev-1); border-radius: var(--r-pill); font-weight: 400; font-size: 12px; white-space: nowrap; }
  .engine .dot { margin-right: 6px; }
  .engine:hover:not(:disabled) { background: var(--hover); border-color: var(--line); color: var(--ink); }
  .source { font-size: 11.5px; padding: 0 4px; }
  .filling { margin: 0; font-size: 12px; color: var(--muted); }
  .formchips { margin-top: 8px; }
</style>
