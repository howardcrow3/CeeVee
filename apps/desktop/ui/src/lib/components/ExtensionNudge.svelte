<script lang="ts">
  import { onMount } from 'svelte';
  import { openSettings, settingsUi } from '$lib/settings-ui.svelte';
  import { dismissExtensionBanner, extensionUi, loadExtension } from '$lib/extension-ui.svelte';

  /** `banner` can be closed for good; `line` is a short note beside the apply buttons. Both go away once a browser is connected. */
  let { kind = 'banner' }: { kind?: 'banner' | 'line' } = $props();

  onMount(loadExtension);
  // The person may have just connected a browser in Settings.
  $effect(() => {
    if (!settingsUi.open) void loadExtension();
  });
</script>

{#if extensionUi.connected === false}
  {#if kind === 'line'}
    <p class="note">CeeVee can fill out this application for you in your browser. <button class="link" onclick={() => openSettings('browser')}>Add the browser extension</button></p>
  {:else if !extensionUi.dismissed}
    <div class="nudge" role="region" aria-label="Browser extension">
      <span><b>Let CeeVee fill out job applications for you, automagically.</b> Add the free extension to Chrome, Edge or Brave, then press one button on any application.</span>
      <span class="acts">
        <button class="ghost" onclick={dismissExtensionBanner}>Dismiss</button>
        <button class="primary" onclick={() => openSettings('browser')}>Add the extension</button>
      </span>
    </div>
  {/if}
{/if}

<style>
  .nudge { display: flex; align-items: center; justify-content: space-between; gap: 8px 16px; flex-wrap: wrap; padding: 10px 14px; border-radius: 14px; background: var(--surface); box-shadow: var(--sheen), var(--elev-1); }
  .nudge > span:first-child { flex: 1 1 280px; }
  .acts { display: flex; gap: 8px; flex: none; }
  .note { font-size: 12.5px; color: var(--muted); margin: 0; }
  b { color: var(--ink); font-weight: 550; }
</style>
