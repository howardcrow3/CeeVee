<script lang="ts">
  // One "Import" menu per list screen (turtlebox-ui docs/DATA-ENTRY.md): every way to bring things in
  // sits behind one button, so a page never shows a row of import buttons.
  import { resolve } from '$app/paths';
  import TbIcon from '$lib/turtlebox/TbIcon.svelte';

  type Item = {
    label: string;
    /** A file chooser: the types it accepts, an id for its hidden input, and what to do with the file. */
    accept?: string;
    id?: string;
    onfiles?: (files: ArrayLike<File>) => void;
    /** Or a plain action, or a link to another page. */
    onselect?: () => void;
    href?: string;
    disabled?: boolean;
    why?: string;
  };
  let { items, busy = false }: { items: Item[]; busy?: boolean } = $props();

  let open = $state(false);
  let root: HTMLElement | undefined = $state();
  const inputs: Record<number, HTMLInputElement> = {};

  function pick(it: Item, i: number) {
    open = false;
    if (it.href) return;
    if (it.accept) inputs[i]?.click();
    else it.onselect?.();
  }
  function outside(e: MouseEvent) {
    if (open && root && !root.contains(e.target as Node)) open = false;
  }
  function key(e: KeyboardEvent) {
    if (open && e.key === 'Escape') open = false;
  }
</script>

<svelte:window onclick={outside} onkeydown={key} />

<div class="im" bind:this={root}>
  <button class="ghost" aria-haspopup="menu" aria-expanded={open} disabled={busy} title={busy ? 'An import is already running' : ''} onclick={() => (open = !open)}>
    Import <TbIcon name="caret-down" size={12} />
  </button>
  {#if open}
    <div class="pop" role="menu" aria-label="Import">
      {#each items as it, i (it.label)}
        {#if it.href}
          <a role="menuitem" href={resolve(it.href as '/')} onclick={() => (open = false)}>{it.label}</a>
        {:else}
          <button role="menuitem" class="ghost" disabled={it.disabled} title={it.disabled ? it.why : ''} onclick={() => pick(it, i)}>{it.label}</button>
        {/if}
      {/each}
    </div>
  {/if}
  {#each items as it, i (it.label)}
    {#if it.accept}
      <input id={it.id} type="file" accept={it.accept} hidden bind:this={inputs[i]} onchange={(e) => { const f = (e.currentTarget as HTMLInputElement).files; if (f?.length) it.onfiles?.(f); (e.currentTarget as HTMLInputElement).value = ''; }} />
    {/if}
  {/each}
</div>

<style>
  .im { position: relative; display: inline-flex; }
  .im > button { gap: 6px; }
  .pop { position: absolute; top: calc(100% + 6px); right: 0; z-index: 30; min-width: 220px; display: flex; flex-direction: column; gap: 2px; padding: 6px; border-radius: 14px; background: var(--raised-2); box-shadow: var(--sheen), var(--elev-3); }
  .pop button, .pop a { display: flex; justify-content: flex-start; height: 30px; align-items: center; padding: 0 10px; border-radius: 10px; background: transparent; box-shadow: none; color: var(--body); text-decoration: none; font-size: 13px; }
  .pop button:hover:not(:disabled), .pop a:hover { background: var(--hover); color: var(--ink); }
</style>
