<!-- Turtlebox panel heading (Design 2.0, docs/DESIGN-2.md section 4): a duotone icon tile, the title,
     an optional line under it and tools on the right. Svelte 5. Needs TbIcon.svelte and css/tiles.css. -->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import TbIcon from './TbIcon.svelte';

  let {
    icon,
    title,
    tone = 'accent',
    sub = '',
    tools,
  }: {
    icon: string;
    title: string;
    /** Tone of the icon tile: neutral, accent, ok, warn, danger, info. */
    tone?: string;
    sub?: string;
    /** Links, a segmented control or buttons on the right. */
    tools?: Snippet;
  } = $props();
</script>

<header class="tb-phead">
  <span class="tb-icon-tile" data-tone={tone}><TbIcon name={icon} weight="duotone" size={18} /></span>
  <div class="tb-phead-t"><h2>{title}</h2>{#if sub}<p>{sub}</p>{/if}</div>
  {#if tools}<div class="tb-phead-tools">{@render tools()}</div>{/if}
</header>
