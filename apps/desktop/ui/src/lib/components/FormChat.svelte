<script lang="ts">
  import { tick } from 'svelte';
  import { askForm, keepTurns, keptTurns, recent, type FormTurn, type FormUpdate } from '$lib/formchat';
  import { friendlyError } from '$lib/chat';
  import { openSettings } from '$lib/settings-ui.svelte';

  /** The chat beside a form. It reads the form as it stands, asks the AI, and hands back the new
   *  values. It never saves; the form's own button does that. */
  let {
    form,
    values,
    onfill,
    intro = 'Tell me about it and I will fill in the form. You can change anything here or in the form.',
    placeholder = 'Describe it',
    start = '',
    remember = true,
    compact = false,
    opening,
    followUp,
    chips = []
  }: {
    form: string;
    values: () => Record<string, unknown>;
    onfill: (update: FormUpdate) => void;
    intro?: string;
    placeholder?: string;
    /** A message to send as soon as the chat opens, such as one typed in the main chat. */
    start?: string;
    /** Keep the talk while the person visits other pages. Off for a one-off draft. */
    remember?: boolean;
    /** A shorter pane, for a chat nested inside a form. */
    compact?: boolean;
    /** What CeeVee says first, when the talk is new. Defaults to the intro. */
    opening?: () => string;
    /** After each fill, a question to ask next to fill a gap, or null. */
    followUp?: (update: FormUpdate) => string | null;
    /** Things to tap to say. */
    chips?: string[];
  } = $props();

  function first(): FormTurn[] {
    const kept = remember ? keptTurns(form) : [];
    return kept.length > 0 ? [...kept] : [{ from_person: false, text: opening ? opening() : intro }];
  }
  let turns = $state<(FormTurn & { needsModel?: boolean })[]>(first());
  $effect(() => {
    if (remember) keepTurns(form, turns.filter((t) => !t.needsModel).map(({ from_person, text }) => ({ from_person, text })));
  });

  function clear() {
    if (thinking) return;
    turns = [{ from_person: false, text: opening ? opening() : intro }];
  }
  let draft = $state('');
  let thinking = $state(false);
  let list: HTMLDivElement | undefined = $state();

  async function send(text?: string) {
    const message = (text ?? draft).trim();
    if (message === '' || thinking) return;
    const history = recent(turns.map(({ from_person, text }) => ({ from_person, text })));
    turns = [...turns, { from_person: true, text: message }];
    if (text === undefined) draft = '';
    thinking = true;
    await tick();
    list?.scrollTo({ top: list.scrollHeight });
    const r = await askForm(form, values(), history, message);
    if ('error' in r) {
      const f = friendlyError(r.error);
      turns = [...turns, { from_person: false, text: f.text, needsModel: f.needsModel }];
    } else {
      const said = [r.reply, ...r.notes].filter(Boolean).join(' ') || 'Done.';
      onfill(r);
      await tick();
      const next = followUp?.(r);
      turns = [...turns, { from_person: false, text: next ? `${said} ${next}` : said }];
    }
    thinking = false;
    await tick();
    list?.scrollTo({ top: list.scrollHeight });
  }

  // Sends the hand-off message when the chat opens, or when a new one arrives while it is open.
  let sent = '';
  $effect(() => {
    const m = start.trim();
    if (m !== '' && m !== sent) {
      sent = m;
      send(m);
    }
  });

  function onKey(e: KeyboardEvent) {
    if (e.key === 'Enter' && !e.shiftKey) {
      e.preventDefault();
      send();
    }
  }
</script>

<section class="fc" class:compact aria-label="Chat">
  <header class="head">
    <span class="label">Chat</span>
    {#if turns.length > 1}<button type="button" class="link" onclick={clear} disabled={thinking}>Start over</button>{/if}
  </header>
  <div class="scroll" bind:this={list}>
    <ol class="turns" aria-live="polite">
      {#each turns as t, i (i)}
        <li class={t.from_person ? 'user' : 'assistant'}>
          <span class="who">{t.from_person ? 'You' : 'CeeVee'}</span>
          <p>{t.text}</p>
          {#if t.needsModel}<button class="link" onclick={() => openSettings('ai')}>Download it in Settings</button>{/if}
        </li>
      {/each}
      {#if thinking}
        <li class="assistant" aria-busy="true">
          <span class="who">CeeVee</span>
          <p class="note"><span class="tb-dots" aria-hidden="true"><i></i><i></i><i></i></span> <span class="sr-only">Thinking</span></p>
        </li>
      {/if}
    </ol>
  </div>
  {#if chips.length > 0 && !thinking}
    <div class="chips">
      {#each chips as c (c)}<button type="button" class="chip" onclick={() => send(c)}>{c}</button>{/each}
    </div>
  {/if}
  <div class="composer">
    <textarea aria-label="Message CeeVee" rows="2" {placeholder} bind:value={draft} onkeydown={onKey}></textarea>
    <div class="bar"><button onclick={() => send()} disabled={thinking || draft.trim() === ''} title={thinking ? 'CeeVee is answering' : draft.trim() === '' ? 'Type a message first' : ''}>Send</button></div>
  </div>
</section>

<style>
  .fc.compact { height: auto; min-height: 280px; max-height: 60vh; }
  .scroll { flex: 1; overflow-y: auto; min-height: 0; display: flex; flex-direction: column; gap: 8px; }
  .turns { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 8px; }
  .turns li { display: flex; flex-direction: column; align-items: flex-start; }
  .turns li.user { align-items: flex-end; }
  .turns p { margin: 0; white-space: pre-wrap; padding: 6px 10px; border-radius: 14px; border: 0; box-shadow: var(--sheen), var(--elev-1); background: var(--surface); max-width: 92%; }
  .turns li.user p { background: var(--selected); }
  .note { margin: 0; }
  .composer { display: flex; flex-direction: column; gap: 6px; border: 0; box-shadow: var(--sheen), var(--elev-1); border-radius: 14px; background: var(--surface); padding: 8px; }
  .composer textarea { border: 0; background: transparent; resize: none; padding: 4px; font: inherit; color: var(--ink); width: 100%; box-sizing: border-box; }
  .composer textarea:focus { outline: none; }
  .composer:focus-within { outline: 2px solid var(--focus-ring); outline-offset: 2px; }
  .bar { display: flex; justify-content: flex-end; }
  .fc { display: flex; flex-direction: column; gap: 8px; height: calc(100vh - 96px); min-height: 360px; padding: 12px; border: 0; box-shadow: var(--sheen), var(--elev-1); border-radius: 14px; background: var(--paper); box-sizing: border-box; }
  .head { display: flex; align-items: center; justify-content: space-between; }
  .who { font-size: 11px; color: var(--muted); padding: 0 4px 2px; }
  .chips { display: flex; flex-wrap: wrap; gap: 6px; }
  .chip { height: 22px; padding: 0 10px; border-radius: var(--r-pill); background: var(--surface); color: var(--body); border: 0; box-shadow: var(--sheen), var(--elev-1); font-size: 12px; }
  .chip:hover:not(:disabled) { background: var(--hover); color: var(--ink); }
</style>
