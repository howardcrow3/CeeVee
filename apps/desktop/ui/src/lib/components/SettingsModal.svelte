<script lang="ts">
  import { restartSetup } from '$lib/setup-ui.svelte';
  import { goto } from '$app/navigation';
  import { resolve } from '$app/paths';
  import { settingsTabs, type SettingsTab } from '$lib/settings';
  import { settingsUi, closeSettings } from '$lib/settings-ui.svelte';
  import { forSettings } from '$lib/help';
  import { openHelp } from '$lib/help-ui.svelte';
  import { licenseUi } from '$lib/license-ui.svelte';
  import LicensePanel from './LicensePanel.svelte';
  import AiPanel from './AiPanel.svelte';
  import BoardsPanel from './BoardsPanel.svelte';
  import MailAccountPanel from './MailAccountPanel.svelte';
  import AnalyticsPanel from './AnalyticsPanel.svelte';
  import ExtensionPanel from './ExtensionPanel.svelte';
  import McpPanel from './McpPanel.svelte';
  import AboutPanel from './AboutPanel.svelte';
  import UpdatesPanel from './UpdatesPanel.svelte';
  import BackupsPanel from './BackupsPanel.svelte';
  import CompanyNewsPanel from './CompanyNewsPanel.svelte';
  import StartupPanel from './StartupPanel.svelte';
  import TipsPanel from './TipsPanel.svelte';
  import DeleteDataPanel from './DeleteDataPanel.svelte';

  let dialog: HTMLDivElement | undefined = $state();
  $effect(() => {
    if (settingsUi.open) dialog?.focus();
  });
  function pick(id: SettingsTab) {
    settingsUi.tab = id;
  }
  function runSetup() {
    restartSetup();
    closeSettings();
    void goto(resolve('/welcome'));
  }
  function help() {
    closeSettings();
    openHelp(forSettings(settingsUi.tab)[0]?.slug ?? null);
  }
  function onKey(e: KeyboardEvent) {
    if (settingsUi.open && e.key === 'Escape') closeSettings();
  }
</script>

<svelte:window onkeydown={onKey} />

{#if settingsUi.open}
  <div class="scrim" role="presentation" onclick={closeSettings}></div>
  <div class="modal" role="dialog" aria-modal="true" aria-label="Settings" tabindex="-1" bind:this={dialog}>
    <nav class="tabs" aria-label="Settings sections">
      <h2>Settings</h2>
      {#each settingsTabs as t (t.id)}
        <button class:on={settingsUi.tab === t.id} aria-current={settingsUi.tab === t.id ? 'page' : undefined} onclick={() => pick(t.id)}>{t.label}</button>
      {/each}
    </nav>
    <div class="pane">
      <header>
        <h2>{settingsTabs.find((t) => t.id === settingsUi.tab)?.label}</h2>
        <button class="ghost help" onclick={help}>Help</button>
        <button class="ghost close" aria-label="Close settings" onclick={closeSettings}>Close</button>
      </header>
      <div class="body">
        {#if settingsUi.tab === 'general'}
          <LicensePanel />
          <!-- The Mac App Store updates the app and has no login item, so it has neither of these. -->
          {#if !licenseUi.view?.store}
            <UpdatesPanel />
            <StartupPanel />
          {/if}
          <CompanyNewsPanel />
          <TipsPanel />
          <section>
            <h2>Setup</h2>
            <p>Go through the setup steps again: license terms, AI, Gmail, job type, resume and the browser extension. Finished steps show as done and can be redone.</p>
            <button class="ghost" onclick={runSetup}>Run setup again</button>
          </section>
        {:else if settingsUi.tab === 'ai'}
          <AiPanel />
        {:else if settingsUi.tab === 'search'}
          <BoardsPanel />
        {:else if settingsUi.tab === 'accounts'}
          <MailAccountPanel />
        {:else if settingsUi.tab === 'browser'}
          <ExtensionPanel />
        {:else if settingsUi.tab === 'ai-apps'}
          <McpPanel />
        {:else if settingsUi.tab === 'backups'}
          <BackupsPanel />
        {:else if settingsUi.tab === 'privacy'}
          <AnalyticsPanel mode="settings" />
          <AboutPanel />
          <DeleteDataPanel />
        {/if}
      </div>
    </div>
  </div>
{/if}

<style>
  .scrim { position: fixed; inset: 0; background: var(--scrim); z-index: 30; }
  .modal { position: fixed; z-index: 31; top: 50%; left: 50%; transform: translate(-50%, -50%); width: min(860px, calc(100vw - 48px));
    height: min(620px, calc(100vh - 48px)); display: grid; grid-template-columns: 180px 1fr; background: var(--surface);
    border: 0; box-shadow: var(--sheen), var(--elev-1); border-radius: 18px; box-shadow: var(--shadow-pop); overflow: hidden; outline: none; }
  .tabs { background: var(--sidebar); border-right: 1px solid var(--line); padding: 12px 8px; display: flex; flex-direction: column; gap: 1px; }
  .tabs h2 { font-size: 15px; padding: 4px 8px 12px; margin: 0; }
  .tabs button { height: 28px; padding: 0 8px; border: 0; background: transparent; color: var(--body); text-align: left; justify-content: flex-start;
    font-size: 13px; border-radius: 10px; }
  .tabs button:hover:not(:disabled) { background: var(--hover); color: var(--ink); }
  .tabs button.on { background: var(--selected); color: var(--ink); font-weight: 500; }
  .pane { display: flex; flex-direction: column; min-width: 0; min-height: 0; }
  header { display: flex; align-items: center; justify-content: space-between; padding: 12px 16px; border-bottom: 1px solid var(--line); }
  header h2 { margin: 0; font-size: 15px; }
  header .help { margin-left: auto; margin-right: 8px; }
  .body { padding: 16px; overflow-y: auto; display: flex; flex-direction: column; gap: 24px; }
  /* One rhythm for every tab: the same width, gap and top edge, whichever panel is showing. */
  .body > :global(section) { display: flex; flex-direction: column; align-items: flex-start; gap: 10px; max-width: 760px; margin: 0; }
  .body > :global(section) :global(h3) { margin-top: 6px; }
  .body :global(pre), .body :global(.item) { border-radius: 14px; }
  .body :global(.row), .body :global(.line) { margin: 0; }
</style>
