<!-- Turtlebox icon (v0.12). Phosphor icons, regular or duotone. Rules: docs/ICONS.md.
     Copy with js/tb-icon.js, js/tb-icon.d.ts and js/tb-icons.js into one folder of the app. -->
<script lang="ts">
  import { iconPaths, type IconWeight } from './tb-icon.js';
  let {
    name,
    weight = 'regular',
    size = 16,
    label = '',
    class: cls = '',
  }: { name: string; weight?: IconWeight; size?: number | string; label?: string; class?: string } = $props();
  let paths = $derived(iconPaths(name, weight));
</script>

<svg
  class={`tb-icon ${cls}`}
  viewBox="0 0 256 256"
  width={size}
  height={size}
  fill="currentColor"
  role={label ? 'img' : undefined}
  aria-label={label || undefined}
  aria-hidden={label ? undefined : 'true'}
>
  {#each paths as p, i (i)}
    {#if p.length > 1}<path d={p[0]} class="tb-icon-duo" opacity={p[1]} />{:else}<path d={p[0]} />{/if}
  {/each}
</svg>
