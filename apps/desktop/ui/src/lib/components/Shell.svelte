<script lang="ts">
  import { page } from '$app/state';
  import { resolve } from '$app/paths';
  import { sections, isCurrent } from '$lib/nav';
  import TbIcon from '$lib/turtlebox/TbIcon.svelte';
  import ChatPane from './ChatPane.svelte';
  import { chatPane, toggleChatPane, chatFocus } from '$lib/chat-ui.svelte';
  import HelpPanel from './HelpPanel.svelte';
  import { closeHelp, helpPanel, openHelp } from '$lib/help-ui.svelte';
  import TipCard from './TipCard.svelte';
  import CrashNotice from './CrashNotice.svelte';
  import UpdateBanner from './UpdateBanner.svelte';
  import AnalyticsPanel from './AnalyticsPanel.svelte';
  import FeedbackDialog from './FeedbackDialog.svelte';
  import AccountMenu from './AccountMenu.svelte';
  import SettingsModal from './SettingsModal.svelte';
  import DownloadsPanel from './DownloadsPanel.svelte';
  import { modelDownload } from '$lib/downloads.svelte';
  import { onMount } from 'svelte';
  import { listen, type UnlistenFn } from '@tauri-apps/api/event';
  import { commands } from '$lib/bindings';
  import { goto } from '$app/navigation';
  import { syncTerms } from '$lib/terms';
  import { setup } from '$lib/setup-ui.svelte';
  import { setGoHandler } from '$lib/turtlebox/tb-go.js';
  let { children } = $props();
  // Help and chat share the right-hand column.
  let chatShown = $derived(chatPane.open && !helpPanel.open);
  function toggleChat() {
    const covered = helpPanel.open;
    closeHelp();
    if (!covered || !chatPane.open) toggleChatPane();
  }
  let canFeedback = $state(false);
  let feedbackOpen = $state(false);
  // The browser extension's "Review in CeeVee": open Jobs on the jobs that were sent.
  onMount(() => {
    let stop: UnlistenFn | undefined;
    listen<number[]>('show-jobs', async (e) => {
      // The path goes through resolve(); only the query is added after it.
      // eslint-disable-next-line svelte/no-navigation-without-resolve
      if (await syncTerms()) void goto(`${resolve('/jobs')}?sent=${e.payload.join(',')}`);
    }).then((u) => (stop = u), () => { /* outside the desktop app */ });
    return () => stop?.();
  });
  onMount(async () => {
    // Links inside empty states and hints go to a page by its path.
    setGoHandler((to: string) => {
      if (to.startsWith('/')) void goto(resolve(to as '/'));
    });
    // First run: the setup wizard opens first, and everything else waits for the license terms.
    if (!(await syncTerms()) && page.url.pathname !== resolve('/welcome')) void goto(resolve('/welcome'));
    // Pick up a model download already running (started before this window opened).
    void modelDownload.load();
    try {
      canFeedback = await commands.feedbackAvailable();
    } catch {
      // Running outside the desktop app.
    }
  });
</script>

<div class="shell" class:chat={chatPane.open || helpPanel.open}>
  <nav class="side" aria-label="Sections">
    <div class="mark">CeeVee</div>
    <div class="scroll">
      {#if !setup.finished}
        <a href={resolve('/welcome')} class="setup" class:cur={isCurrent('/welcome', page.url.pathname)} aria-current={isCurrent('/welcome', page.url.pathname) ? 'page' : undefined}><TbIcon name="rocket" weight={isCurrent('/welcome', page.url.pathname) ? 'duotone' : 'regular'} size={16} />Setup</a>
      {/if}
      {#each sections as s (s.href)}
        <a href={resolve(s.href)} class:cur={isCurrent(s.href, page.url.pathname)} aria-current={isCurrent(s.href, page.url.pathname) ? 'page' : undefined}><TbIcon name={s.icon} weight={isCurrent(s.href, page.url.pathname) ? 'duotone' : 'regular'} size={16} />{s.label}</a>
      {/each}
    </div>
    <div class="foot">
      <AccountMenu {canFeedback} onfeedback={() => (feedbackOpen = true)} />
    </div>
  </nav>
  <div class="rest">
    <div class="topbar"><button class="ghost helpbtn" aria-pressed={helpPanel.open} onclick={() => (helpPanel.open ? closeHelp() : openHelp())} title="Open or close help"><TbIcon name="book-open" weight={helpPanel.open ? 'duotone' : 'regular'} size={16} />{helpPanel.open ? 'Hide help' : 'Help'}</button><button class="ghost chatbtn" aria-pressed={chatShown} onclick={toggleChat} title="Open or close the chat panel"><TbIcon name="chat-circle" weight={chatShown ? 'duotone' : 'regular'} size={16} />{chatShown ? 'Hide chat' : 'Ask CeeVee'}</button></div>
    <div class="body">
  <div class="pagecol"><main class="content"><DownloadsPanel /><UpdateBanner /><CrashNotice /><AnalyticsPanel mode="ask" />{@render children()}</main><TipCard /></div>
  {#if helpPanel.open}<aside class="chatcol" aria-label="Help"><HelpPanel /></aside>{:else if chatPane.open}<aside class="chatcol" aria-label="Chat"><ChatPane focus={chatFocus.text} compact /></aside>{/if}
    </div>
  </div>
</div>
<SettingsModal />
{#if canFeedback}<FeedbackDialog bind:open={feedbackOpen} />{/if}

<style>
  .shell { display: grid; grid-template-columns: 220px minmax(0, 1fr); height: 100vh; overflow: hidden; background: var(--canvas); }
  .side { margin: 12px 0 12px 12px; border-radius: 18px; background: var(--raised); box-shadow: var(--sheen), var(--elev-1); padding: 12px 10px 10px; display: flex; flex-direction: column; gap: 2px; height: calc(100vh - 24px); min-height: 0; }
  .scroll { flex: 1; min-height: 0; overflow-y: auto; display: flex; flex-direction: column; gap: 2px; }
  .foot { flex: none; padding-top: 6px; margin-top: 2px; }
  .mark { font-size: 15px; font-weight: 600; letter-spacing: -0.02em; color: var(--ink); padding: 4px 8px 12px; }
  .side a { display: flex; align-items: center; gap: 10px; height: 32px; padding: 0 8px; border-radius: 10px; color: var(--body); text-decoration: none; font-size: 13px; }
  .side a.setup { color: var(--ink); font-weight: 600; margin-bottom: 4px; }
  .side a:hover { background: var(--hover); color: var(--ink); }
  .side a.cur { background: var(--raised-2); box-shadow: var(--sheen), var(--elev-1); color: var(--ink); font-weight: 600; }
  .rest { display: flex; flex-direction: column; min-width: 0; min-height: 0; height: 100vh; }
  /* The chat button sits at the top right, right beside the panel it opens and closes. */
  .topbar { flex: none; display: flex; justify-content: flex-end; gap: 8px; padding: 12px 32px 0; }
  /* Same size and right edge as the page's own action buttons below it. */
  .chatbtn, .helpbtn { height: 30px; padding: 0 14px; border-radius: 10px; font-size: 12.5px; font-weight: 500; gap: 6px; }
  .body { flex: 1; min-height: 0; display: grid; grid-template-columns: minmax(0, 1fr); }
  .shell.chat .body { grid-template-columns: minmax(0, 1fr) 340px; }
  .chatcol { margin: 8px 12px 12px 0; border-radius: 18px; background: var(--raised); box-shadow: var(--sheen), var(--elev-1); padding: 14px; min-height: 0; overflow-y: auto; min-width: 0; }
  /* A side sheet sits beside the chat panel, not over it. */
  .shell.chat :global(.tb-sheet) { right: 364px; width: min(420px, calc(100vw - 600px)); }
  .pagecol { display: flex; flex-direction: column; min-width: 0; min-height: 0; }
  .content { flex: 1; padding: 12px 32px 24px; display: flex; flex-direction: column; gap: 20px; min-width: 0; min-height: 0; overflow-y: auto; }
</style>
