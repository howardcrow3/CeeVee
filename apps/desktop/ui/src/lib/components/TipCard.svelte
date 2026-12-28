<script lang="ts">
  // One tip, in its own row under the page so it covers nothing and moves nothing above it.
  import { spans } from '$lib/help';
  import { openHelp } from '$lib/help-ui.svelte';
  import { closeTip, setTips, tipUi } from '$lib/tips.svelte';
  import HelpText from './HelpText.svelte';

  function more() {
    const slug = tipUi.showing?.article ?? null;
    closeTip();
    openHelp(slug);
  }
</script>

{#if tipUi.showing}
  <aside class="tip" aria-label="Tip">
    <p role="status"><b>Tip</b> <HelpText spans={spans(tipUi.showing.text)} onlink={() => {}} /></p>
    <span class="acts">
      <button class="ghost" onclick={() => setTips(false)}>Turn off tips</button>
      <button class="ghost" onclick={more}>Read more</button>
      <button class="primary" onclick={closeTip}>Got it</button>
    </span>
  </aside>
{/if}

<style>
  .tip { flex: none; display: flex; align-items: center; justify-content: space-between; gap: 8px 16px; flex-wrap: wrap; margin: 0 32px 16px; padding: 10px 14px; border-radius: 14px; background: var(--surface); box-shadow: var(--sheen), var(--elev-1); font-size: 13px; }
  /* Keep clear of the side sheet, which sits left of the chat or help panel when one is open. */
  :global(body:has(.tb-sheet)) .tip { margin-right: 448px; }
  :global(body:has(.tb-sheet) .shell.chat) .tip { margin-right: calc(376px + min(420px, 100vw - 600px)); }
  p { flex: 1 1 200px; margin: 0; color: var(--body); }
  b { color: var(--ink); font-weight: 600; margin-right: 4px; }
  .acts { display: flex; gap: 8px; flex-wrap: wrap; }
</style>
