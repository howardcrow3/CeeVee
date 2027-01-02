<!-- Turtlebox section answers (docs/ONBOARDING.md): a setup stage's sections as a checklist. A round
     mark, the section, its answer and one link. Open sections also take the other two answers
     (I don't have any, Later), which show when the row is pointed at or tabbed into.
     Svelte 5. Copy with tb-setup.js; styles in css/setup.css. -->
<script lang="ts" generics="S extends SetupSection">
  import { answerText, isChecked, type SectionAnswer, type SectionStatus, type SetupSection } from './tb-setup.js';

  let {
    sections,
    label,
    busy = false,
    answers = {},
    onstart,
    onanswer,
  }: {
    sections: S[];
    /** The list's name for screen readers: "Stage 1 sections". */
    label: string;
    busy?: boolean;
    /** The app's words for any answer, such as { found: 'Found in your statements' }. */
    answers?: Partial<Record<SectionStatus, string>>;
    /** Start (or review) a section. */
    onstart: (s: S) => void;
    /** Answer a section; null takes the answer back. */
    onanswer: (s: S, a: SectionAnswer | null) => void;
  } = $props();
</script>

<ol class="tb-sections" aria-label={label}>
  {#each sections as s (s.key)}
    <li data-status={s.status}>
      <span class="tb-sections-mark" aria-hidden="true">
        {#if isChecked(s.status)}<svg viewBox="0 0 16 16"><path d="M4 8.5l2.6 2.5L12 5.5" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" /></svg>{/if}
      </span>
      <span class="tb-sections-t" title={s.detail}>{s.title}</span>
      <span class="tb-sections-a" class:found={s.status === 'found'}>{answerText(s.status, answers)}</span>
      <span class="tb-sections-acts">
        {#if isChecked(s.status)}
          <button type="button" class="tb-sections-link" disabled={busy} onclick={() => onanswer(s, null)} aria-label={`Change the answer for ${s.title}`}>Edit</button>
        {:else if s.status === 'later'}
          <button type="button" class="tb-sections-link" disabled={busy} onclick={() => { onanswer(s, null); onstart(s); }} aria-label={`Do ${s.title} now`}>Do it now</button>
        {:else if s.status === 'found'}
          <button type="button" class="tb-sections-link" onclick={() => onstart(s)} aria-label={`${s.action ?? 'Review'}: ${s.title}`}>Review</button>
        {:else}
          <button type="button" class="tb-sections-link quiet" disabled={busy} onclick={() => onanswer(s, 'none')} aria-label={`I don't have any ${s.title.toLowerCase()}`}>I don't have any</button>
          <button type="button" class="tb-sections-link quiet" disabled={busy} onclick={() => onanswer(s, 'later')} aria-label={`Do ${s.title.toLowerCase()} later`}>Later</button>
          <button type="button" class="tb-sections-link" onclick={() => onstart(s)} aria-label={`${s.action ?? 'Start'}: ${s.title}`}>Start</button>
        {/if}
      </span>
    </li>
  {/each}
</ol>
