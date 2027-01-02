<script lang="ts">
  import type { Autosave } from '$lib/autosave.svelte';

  let { save }: { save: Autosave } = $props();
</script>

<span class="status" role="status" aria-live="polite" data-state={save.state}>
  {#if save.state === 'pending'}Unsaved changes…
  {:else if save.state === 'saving'}Saving…
  {:else if save.state === 'saved'}Saved
  {:else if save.state === 'error'}<span class="bad">Not saved. {save.error}</span> <button class="link" onclick={() => void save.retry()}>Try again</button>
  {/if}
</span>

<style>
  .status { font-size: 12px; color: var(--muted); min-height: 1em; }
  .bad { color: var(--danger, #b3261e); }
</style>
