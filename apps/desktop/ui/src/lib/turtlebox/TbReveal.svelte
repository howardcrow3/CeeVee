<!-- Turtlebox reveal (docs/ONBOARDING.md): the gamified payoff after each setup stage. It takes the
     whole window: a kicker ("Stage 1 complete · Add your accounts"), a heading, the app's own hero
     (children: a big number, bars or a chart), up to three findings, the screens that just opened,
     and one button on. ✕ or Esc closes back to setup. Svelte 5. Styles in css/setup.css. -->
<script lang="ts">
  import { onMount, type Snippet } from 'svelte';

  let {
    kicker,
    heading = '',
    findings = [],
    opened = [],
    openedNote = 'Now open in the sidebar. Click one to look around.',
    primary,
    onprimary,
    onclose,
    closeTitle = 'Close (Esc). You can see this again from setup.',
    stage,
    testid = 'reveal',
    children,
  }: {
    kicker: string;
    heading?: string;
    /** Up to three things the stage found, each a title and a sentence. */
    findings?: { title: string; body: string }[];
    /** Screens this stage opened. The first three show as chips, then "+ n more". */
    opened?: { label: string; onclick: () => void }[];
    openedNote?: string;
    /** The button on: "Stage 2: tidy what came in", or "Go to Overview" after the last stage. */
    primary: string;
    onprimary: () => void;
    onclose: () => void;
    closeTitle?: string;
    stage?: number;
    testid?: string;
    children?: Snippet;
  } = $props();

  // The reveal sits on top of everything, outside the screen it came from.
  function portal(el: HTMLElement) {
    document.body.appendChild(el);
    return { destroy: () => el.remove() };
  }

  onMount(() => {
    const key = (e: KeyboardEvent) => e.key === 'Escape' && onclose();
    window.addEventListener('keydown', key);
    return () => window.removeEventListener('keydown', key);
  });
</script>

<div class="tb-reveal-scrim" role="presentation" use:portal>
  <span class="tb-reveal-ring r1" aria-hidden="true"></span><span class="tb-reveal-ring r2" aria-hidden="true"></span>
  <div class="tb-reveal" role="dialog" aria-modal="true" aria-labelledby={`${testid}-kicker`} data-testid={testid} data-stage={stage}>
    <button type="button" class="tb-reveal-x" aria-label="Close" title={closeTitle} onclick={onclose}>
      <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M6 6l12 12M18 6L6 18" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" /></svg>
    </button>
    <p class="tb-reveal-kicker" id={`${testid}-kicker`}>{kicker}</p>
    {#if heading}<p class="tb-reveal-heading">{heading}</p>{/if}

    {@render children?.()}

    {#if findings.length}
      <div class="tb-reveal-finds">
        {#each findings.slice(0, 3) as f (f.title)}
          <div class="tb-reveal-find"><p class="tb-reveal-fk">Found</p><p class="tb-reveal-ft">{f.title}</p><p class="tb-reveal-fb">{f.body}</p></div>
        {/each}
      </div>
    {/if}

    <div class="tb-reveal-foot">
      <div>
        {#if opened.length}
          <p class="tb-reveal-opens">{openedNote}</p>
          <div class="tb-reveal-chips">
            {#each opened.slice(0, 3) as o (o.label)}<button type="button" class="tb-reveal-chip" onclick={o.onclick}>{o.label}</button>{/each}
            {#if opened.length > 3}<span class="tb-reveal-chip more">+ {opened.length - 3} more</span>{/if}
          </div>
        {/if}
      </div>
      <div class="tb-reveal-go">
        <button type="button" class="tb-reveal-primary" onclick={onprimary}>{primary}</button>
      </div>
    </div>
  </div>
</div>
