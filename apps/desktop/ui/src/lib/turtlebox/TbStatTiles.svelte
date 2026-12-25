<!-- Turtlebox stat tiles (Design 2.0, docs/DESIGN-2.md section 4): the headline numbers across the top
     of a screen. Svelte 5. Copy this file and TbIcon.svelte (with tb-icon.js, tb-icons.js) into one
     folder, with css/tiles.css and css/icons.css. -->
<script lang="ts" module>
  export type TileTone = 'neutral' | 'accent' | 'ok' | 'warn' | 'danger' | 'info';
  /** One headline number. */
  export interface StatTile {
    key: string;
    /** Phosphor icon name (icons/names.txt). */
    icon: string;
    tone?: TileTone;
    value: string;
    label: string;
    note?: string;
    noteTone?: TileTone;
    /** The one dark emphasis tile on the screen. Use at most once. */
    inverse?: boolean;
    /** Makes the tile a button, such as "Review" on Needs a category. */
    onclick?: () => void;
    /** Words for the button, shown in its corner and read in its name, such as "Review". */
    action?: string;
  }
</script>

<script lang="ts">
  import TbIcon from './TbIcon.svelte';

  let { tiles, label = 'Headline numbers', testid = 'stat-tiles' }: { tiles: StatTile[]; label?: string; testid?: string } = $props();
</script>

{#if tiles.length}
  <section class="tb-stat-tiles" aria-label={label} data-testid={testid}>
    {#each tiles as t (t.key)}
      {#if t.onclick}
        <button type="button" class="tb-stat-tile" class:inverse={t.inverse} onclick={t.onclick} data-testid={`tile-${t.key}`} aria-label={`${t.label}: ${t.value}${t.note ? `, ${t.note}` : ''}${t.action ? `. ${t.action}` : ''}`}>
          {@render body(t)}
        </button>
      {:else}
        <div class="tb-stat-tile" class:inverse={t.inverse} data-testid={`tile-${t.key}`}>{@render body(t)}</div>
      {/if}
    {/each}
  </section>
{/if}

{#snippet body(t: StatTile)}
  <span class="tb-icon-tile" data-tone={t.inverse ? undefined : t.tone}><TbIcon name={t.icon} weight="duotone" size={18} /></span>
  <b class="tb-stat-val">{t.value}</b>
  <span class="tb-stat-lbl">{t.label}</span>
  {#if t.note}<span class="tb-stat-note" data-tone={t.noteTone}>{t.note}</span>{/if}
  {#if t.action}<span class="tb-stat-act" aria-hidden="true">{t.action}</span>{/if}
{/snippet}
