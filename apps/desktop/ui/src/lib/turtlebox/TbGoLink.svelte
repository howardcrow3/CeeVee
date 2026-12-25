<!-- Turtlebox go-to link (docs/DESIGN-2.md, "Empty states and hints"): a link inside a sentence
     ("Import a statement, connect a bank, or add one by hand") that takes the person to the place it
     names. Svelte 5. Copy with tb-go.js; the app calls setGoHandler once at start. -->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import { goTo, type GoTarget } from './tb-go.js';

  let { to, onclick, children }: { to: GoTarget; /** Do this instead of going to `to`. */ onclick?: () => void; children: Snippet } = $props();
</script>

<button type="button" class="link tb-link" data-goto={to} onclick={() => (onclick ? onclick() : goTo(to))}>{@render children()}</button>
