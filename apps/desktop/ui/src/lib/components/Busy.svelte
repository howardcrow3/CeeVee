<script lang="ts">
  import type { Snippet } from 'svelte';
  // A status line with the shared spinner. Pass `bar` for long work with no known total.
  let { children, bar = false }: { children: Snippet; bar?: boolean } = $props();
</script>

<div role="status">
  <div class="tb-busy"><span class="tb-spinner" aria-hidden="true"></span><span>{@render children()}</span></div>
  {#if bar}<div class="tb-progress tb-indeterminate" aria-hidden="true" style="margin-top:6px;max-width:240px"><i></i></div>{/if}
</div>
