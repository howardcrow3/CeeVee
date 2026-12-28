<script lang="ts">
  import type { Span } from '$lib/help';
  // One line of a help article: words, bold names of things on screen, and links.
  let { spans, onlink }: { spans: Span[]; onlink: (to: string) => void } = $props();
</script>

{#each spans as s, i (i)}{#if s.kind === 'bold'}<strong>{s.text}</strong>{:else if s.kind === 'italic'}<em>{s.text}</em>{:else if s.kind === 'code'}<code>{s.text}</code>{:else if s.kind === 'link'}<button type="button" class="link" onclick={() => onlink(s.to)}>{s.text}</button>{:else}{s.text}{/if}{/each}

<style>
  strong { font-weight: 600; color: var(--ink); }
  code { font-family: ui-monospace, monospace; font-size: 12px; overflow-wrap: anywhere; }
  .link { display: inline; height: auto; min-height: 0; padding: 0; border: 0; background: none; box-shadow: none; color: var(--ink); font: inherit; text-align: left; text-decoration: underline; text-underline-offset: 2px; white-space: normal; }
  .link:hover:not(:disabled) { background: none; text-decoration-thickness: 2px; }
</style>
