<script lang="ts">
  import { tick } from 'svelte';
  import { askForm, recent, type FormTurn, type FormUpdate } from '$lib/formchat';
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
    start = ''
  }: {
    form: string;
    values: () => Record<string, unknown>;
    onfill: (update: FormUpdate) => void;
    intro?: string;
    placeholder?: string;
    /** A message to send as soon as the chat opens, such as one typed in the main chat. */
    start?: string;
  } = $props();

  let turns = $state<(FormTurn & { needsModel?: boolean })[]>([]);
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
      turns = [...turns, { from_person: false, text: [r.reply, ...r.notes].filter(Boolean).join(' ') || 'Done.' }];
      onfill(r);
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

<section class="fc" aria-label="Chat">
  <div class="scroll" bind:this={list}>
    {#if turns.length === 0}<p class="note">{intro}</p>{/if}
    <ol class="turns" aria-live="polite">
      {#each turns as t, i (i)}
        <li class={t.from_person ? 'user' : 'assistant'}>
          <p>{t.text}</p>
          {#if t.needsModel}<button class="link" onclick={() => openSettings('ai')}>Download it in Settings</button>{/if}
        </li>
      {/each}
      {#if thinking}<li class="assistant"><p class="note">Thinking</p></li>{/if}
    </ol>
  </div>
  <div class="composer">
    <textarea aria-label="Message CeeVee" rows="2" {placeholder} bind:value={draft} onkeydown={onKey}></textarea>
    <div class="bar"><button onclick={() => send()} disabled={thinking || draft.trim() === ''} title={thinking ? 'CeeVee is answering' : draft.trim() === '' ? 'Type a message first' : ''}>Send</button></div>
  </div>
</section>

<style>
  .fc { display: flex; flex-direction: column; gap: 8px; min-height: 240px; max-height: 70vh; }
  .scroll { flex: 1; overflow-y: auto; min-height: 0; display: flex; flex-direction: column; gap: 8px; }
  .turns { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 8px; }
  .turns li { display: flex; flex-direction: column; align-items: flex-start; }
  .turns li.user { align-items: flex-end; }
  .turns p { margin: 0; white-space: pre-wrap; padding: 6px 10px; border-radius: var(--r-md); border: 1px solid var(--line); background: var(--surface); max-width: 92%; }
  .turns li.user p { background: var(--selected); }
  .note { margin: 0; }
  .composer { display: flex; flex-direction: column; gap: 6px; border: 1px solid var(--border-control); border-radius: var(--r-md); background: var(--surface); padding: 8px; }
  .composer textarea { border: 0; background: transparent; resize: none; padding: 4px; font: inherit; color: var(--ink); width: 100%; box-sizing: border-box; }
  .composer textarea:focus { outline: none; }
  .composer:focus-within { outline: 2px solid var(--focus-ring); outline-offset: 2px; }
  .bar { display: flex; justify-content: flex-end; }
</style>
