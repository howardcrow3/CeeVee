<!-- Turtlebox "Left for later" (docs/ONBOARDING.md): every section answered "Do it later", with a
     way back. Nothing here blocks a stage. Svelte 5. Styles in css/setup.css. -->
<script lang="ts" generics="S extends { key: string; title: string; stage?: number }">
  let {
    items,
    busy = false,
    onpick,
    title = 'Left for later',
    note = 'Nothing here blocks a stage. The plan counts each one as none until you fill it in.',
    empty = 'Nothing yet. Anything you skip waits here, with a way back.',
    testid = 'left-for-later',
  }: {
    items: S[];
    busy?: boolean;
    /** Answer this one now. */
    onpick: (s: S) => void;
    title?: string;
    note?: string;
    empty?: string;
    testid?: string;
  } = $props();
</script>

<section class="tb-setup-side" aria-labelledby={`${testid}-title`} data-testid={testid}>
  <h2 id={`${testid}-title`}>{title}</h2>
  {#if items.length}
    <p class="tb-setup-sidenote">{note}</p>
    <ul class="tb-later">
      {#each items as s (s.key)}
        <li>
          <button type="button" class="tb-later-row" disabled={busy} onclick={() => onpick(s)} aria-label={`Answer ${s.title} now`}><b>{s.title}</b>{#if s.stage}<small>Stage {s.stage}</small>{/if}</button>
        </li>
      {/each}
    </ul>
  {:else}
    <p class="tb-setup-sidenote">{empty}</p>
  {/if}
</section>
