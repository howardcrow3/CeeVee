<!-- Turtlebox "Revealed so far" (docs/ONBOARDING.md): the dark card beside the setup list, with each
     reveal seen so far in one line and the next one. Click a line to see that reveal again.
     The app works out the lines; this draws them. Svelte 5. Styles in css/setup.css. -->
<script lang="ts">
  let {
    seen,
    next = '',
    empty = '',
    title = 'Revealed so far',
    onopen,
  }: {
    /** One per reveal already seen: its stage, its name, and a short line of what it found. */
    seen: { n: number; name: string; line?: string }[];
    /** The next reveal's name ("Where every dollar goes"), or empty once all are seen. */
    next?: string;
    /** Shown before the first reveal ("Finish stage 1 to see …"). */
    empty?: string;
    title?: string;
    onopen: (n: number) => void;
  } = $props();
</script>

<section class="tb-revealed" aria-labelledby="tb-revealed-title">
  <h2 id="tb-revealed-title">{title}</h2>
  {#if !seen.length && empty}<p class="tb-revealed-none">{empty}</p>{/if}
  {#each seen as r (r.n)}
    <button type="button" class="tb-revealed-line" onclick={() => onopen(r.n)} aria-label={`See ${r.name.toLowerCase()} again`}>
      <b>{r.name}</b>{#if r.line}<small>{r.line}</small>{/if}
    </button>
  {/each}
  {#if next}<p class="tb-revealed-next">Next: {next.toLowerCase()}</p>{/if}
</section>
