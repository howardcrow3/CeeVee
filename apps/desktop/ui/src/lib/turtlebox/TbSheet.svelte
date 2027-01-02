<!-- Turtlebox side sheet (Design 2.0, docs/DATA-ENTRY.md "Side sheet"). One thing up close, sliding in
     from the right while the screen beside it stays usable. Title is the thing's name, the save state
     sits beside it, Esc or ✕ closes. Everything inside autosaves (tb-autosave.svelte.js); no Save button.
     Svelte 5. Copy this file and TbIcon.svelte (with tb-icon.js, tb-icons.js) into one folder, with css/sheet.css. -->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import TbIcon from './TbIcon.svelte';
  import { saveStateText, type SaveState } from './tb-autosave.js';

  let {
    title,
    sub = '',
    icon = '',
    saveState = 'idle',
    error = '',
    onretry,
    onclose,
    testid = 'side-sheet',
    children,
    footer,
  }: {
    /** The thing's name, or a placeholder such as "New mortgage" until it has one. */
    title: string;
    sub?: string;
    /** A TbIcon name for the tile beside the title. */
    icon?: string;
    saveState?: SaveState;
    error?: string;
    onretry?: () => void;
    onclose: () => void;
    testid?: string;
    children: Snippet;
    footer?: Snippet;
  } = $props();

  let el = $state<HTMLElement | null>(null);
  $effect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.key !== 'Escape' || e.defaultPrevented) return;
      // Esc inside an open suggestion list or menu belongs to that first.
      const t = e.target as HTMLElement | null;
      if (t?.closest("[role='listbox'],[role='menu']")) return;
      onclose();
    };
    window.addEventListener('keydown', key);
    return () => window.removeEventListener('keydown', key);
  });
  // Focus the first field when it opens.
  $effect(() => {
    el?.querySelector<HTMLElement>('input,select,textarea')?.focus();
  });
</script>

<div class="tb-sheet" role="dialog" aria-modal="false" aria-labelledby={`${testid}-title`} data-testid={testid} bind:this={el}>
  <header class="tb-sheet-head">
    {#if icon}<span class="tb-sheet-tile"><TbIcon name={icon} size={18} /></span>{/if}
    <div class="tb-sheet-title">
      <b id={`${testid}-title`}>{title}</b>
      {#if sub}<small>{sub}</small>{/if}
    </div>
    <span class="tb-save-tag" data-state={saveState} role="status" data-testid={`${testid}-state`}>{saveStateText(saveState)}</span>
    <button type="button" class="tb-sheet-x" aria-label="Close" onclick={onclose}><TbIcon name="x" size={16} /></button>
  </header>
  {#if saveState === 'error' && error}
    <p class="tb-sheet-err" role="alert">{error}{#if onretry} <button type="button" class="link" onclick={onretry}>Try again</button>{/if}</p>
  {/if}
  <div class="tb-sheet-body">{@render children()}</div>
  {#if footer}<footer class="tb-sheet-foot">{@render footer()}</footer>{/if}
</div>
