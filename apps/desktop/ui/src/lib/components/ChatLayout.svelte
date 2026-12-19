<script lang="ts">
  import type { Snippet } from 'svelte';
  import { chatFocus } from '$lib/chat-ui.svelte';

  /** The chat lives in the app shell now. This only tells it what the page is about. */
  let { focus = '', bar, children }: { focus?: string; bar?: Snippet; children: Snippet } = $props();
  $effect(() => {
    chatFocus.text = focus;
    return () => {
      chatFocus.text = '';
    };
  });
</script>

<div class="main">
  {#if bar}<div class="tog">{@render bar()}</div>{/if}
  {@render children()}
</div>

<style>
  .main { display: flex; flex-direction: column; gap: 12px; min-width: 0; }
  .tog { display: flex; align-items: flex-start; justify-content: flex-end; gap: 8px; }
</style>
