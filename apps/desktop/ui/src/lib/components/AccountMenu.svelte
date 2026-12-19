<script lang="ts">
  import { openSettings } from '$lib/settings-ui.svelte';
  import { onMount } from 'svelte';
  import { applyTheme, loadTheme, saveTheme, type ThemeChoice } from '$lib/theme';
  import { settingsTabs } from '$lib/settings';
  import { pillText, menuLicense } from '$lib/license';
  import { accountHeader, themeChoices } from '$lib/account-menu';
  import { googleAccount } from '$lib/inbox';
  import { commands } from '$lib/bindings';
  import { licenseUi, openBuyPage, refreshLicense } from '$lib/license-ui.svelte';

  let { canFeedback = false, onfeedback }: { canFeedback?: boolean; onfeedback?: () => void } = $props();
  let open = $state(false);
  let theme = $state<ThemeChoice>('system');
  let root: HTMLDivElement | undefined = $state();
  let profileName = $state('');
  let profileEmail = $state('');
  let googleAddress = $state<string | undefined>(undefined);

  let pill = $derived(pillText(licenseUi.view));
  // Buying is one click away once the trial is nearly over or has ended.
  let showBuy = $derived.by(() => {
    const l = menuLicense(licenseUi.view);
    return !!l && l.buy && l.tone !== 'ok';
  });
  let head = $derived(accountHeader(profileName, profileEmail, googleAddress));

  async function loadWho() {
    try {
      const [p, m] = await Promise.all([commands.getProfileView(), commands.listMailAccounts()]);
      if (p.status === 'ok') {
        profileName = p.data.full_name;
        profileEmail = p.data.email;
      }
      if (m.status === 'ok') googleAddress = googleAccount(m.data)?.address;
    } catch {
      // The header just shows the generic label.
    }
  }

  function toggle() {
    open = !open;
    if (open) {
      void refreshLicense();
      void loadWho();
    }
  }

  onMount(() => {
    void refreshLicense();
    void loadWho();
    theme = loadTheme();
    applyTheme(theme, document.documentElement);
  });

  function setTheme(t: ThemeChoice) {
    theme = t;
    saveTheme(t);
    applyTheme(t, document.documentElement);
  }
  function onWindowClick(e: MouseEvent) {
    if (open && root && !root.contains(e.target as Node)) open = false;
  }
  function onKey(e: KeyboardEvent) {
    if (e.key === 'Escape') open = false;
  }
</script>

<svelte:window onclick={onWindowClick} onkeydown={onKey} />

<div class="account" bind:this={root}>
  {#if open}
    <div class="menu" role="menu" aria-label="Account">
      <div class="head" role="group" aria-label="Signed in as">
        <span class="avatar" aria-hidden="true">{head.initial}</span>
        <span class="id">
          <span class="nm">{head.name}</span>
          {#if head.email}<span class="em" title={head.email}>{head.email}</span>{/if}
        </span>
        {#if pill}<button class="tag {pill.tone}" title="License details" onclick={() => { open = false; openSettings('general'); }}>{pill.text}</button>{/if}
        {#if showBuy}<button class="buy" onclick={() => { open = false; void openBuyPage(); }}>Buy</button>{/if}
      </div>
      <div class="sep"></div>
      {#each settingsTabs as t (t.id)}
        <button role="menuitem" onclick={() => { open = false; openSettings(t.id); }}>{t.label}</button>
      {/each}
      <div class="sep"></div>
      <div class="bottom">
        {#if canFeedback}
          <button class="fb" role="menuitem" onclick={() => { open = false; onfeedback?.(); }}>Send feedback</button>
        {:else}<span></span>{/if}
        <div class="seg" role="group" aria-label="Theme">
          {#each themeChoices as t (t.value)}
            <button class:on={theme === t.value} aria-pressed={theme === t.value} aria-label={t.label} title={t.label} onclick={() => setTheme(t.value)}>
              <svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                {#if t.value === 'system'}
                  <rect x="2" y="3" width="12" height="8" rx="1.5" /><path d="M6 14h4M8 11v3" />
                {:else if t.value === 'light'}
                  <circle cx="8" cy="8" r="2.6" /><path d="M8 1.5v1.6M8 12.9v1.6M1.5 8h1.6M12.9 8h1.6M3.4 3.4l1.1 1.1M11.5 11.5l1.1 1.1M3.4 12.6l1.1-1.1M11.5 4.5l1.1-1.1" />
                {:else}
                  <path d="M13 9.6A5.5 5.5 0 0 1 6.4 3 5.5 5.5 0 1 0 13 9.6z" />
                {/if}
              </svg>
            </button>
          {/each}
        </div>
      </div>
    </div>
  {/if}
  <button class="trigger" aria-haspopup="menu" aria-expanded={open} onclick={toggle}>
    <span class="avatar" aria-hidden="true">{head.initial}</span>
    <span class="who">
      <span class="n">Account</span>
      {#if pill}<span class="s {pill.tone}">{pill.text}</span>{/if}
    </span>
  </button>
</div>

<style>
  .account { position: relative; }
  .trigger { display: flex; align-items: center; justify-content: flex-start; gap: 8px; width: 100%; min-height: 38px; padding: 4px 6px; border: 0; background: transparent;
    color: var(--ink); font-size: 13px; font-weight: 500; border-radius: 10px; text-align: left; }
  .trigger:hover:not(:disabled) { background: var(--hover); color: var(--ink); }
  .avatar { width: 22px; height: 22px; border-radius: var(--r-pill); background: var(--accent); color: var(--on-accent);
    display: grid; place-items: center; font-size: 11px; font-weight: 600; }
  .who { display: flex; flex-direction: column; min-width: 0; line-height: 1.25; }
  .n { font-size: 13px; font-weight: 500; }
  .s { font-size: 11px; color: var(--muted); font-weight: 400; }
  .s.soon { color: var(--ink); font-weight: 500; }
  .s.ended { color: var(--danger); font-weight: 500; }
  .menu { position: absolute; bottom: calc(100% + 6px); left: 0; right: 0; min-width: 220px; max-height: calc(100vh - 80px); overflow-y: auto; background: var(--surface); border: 0; box-shadow: var(--sheen), var(--elev-1);
    border-radius: 14px; box-shadow: var(--shadow-pop); padding: 4px; display: flex; flex-direction: column; gap: 1px; z-index: 20; }
  .menu > button { display: block; height: 28px; line-height: 28px; padding: 0 8px; border: 0; background: transparent;
    color: var(--body); text-decoration: none; font-size: 13px; text-align: left; border-radius: 10px; }
  .menu > button:hover:not(:disabled) { background: var(--hover); color: var(--ink); }
  .sep { height: 1px; background: var(--line); margin: 4px 0; }
  .head { display: flex; align-items: center; gap: 8px; padding: 6px 8px; }
  .id { display: flex; flex-direction: column; min-width: 0; flex: 1; line-height: 1.25; }
  .nm { font-size: 12.5px; font-weight: 500; color: var(--ink); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .em { font-size: 11px; color: var(--muted); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .tag { background: transparent; height: auto; line-height: 1.3; font-size: 10.5px; padding: 1px 6px; border-radius: var(--r-pill); border: 0; box-shadow: var(--sheen), var(--elev-1); color: var(--body); white-space: nowrap; }
  .tag.soon { color: var(--ink); border-color: var(--accent); }
  .tag.ended { color: var(--danger); border-color: var(--danger); }
  .buy { height: 22px; line-height: 22px; padding: 0 8px; border: 0; border-radius: 10px; background: var(--ink); color: var(--on-ink); font-size: 11.5px; font-weight: 500; }
  .bottom { display: flex; align-items: center; justify-content: space-between; padding: 0 2px 0 0; }
  .menu > button, .bottom .fb { font-size: 12.5px; }
  .bottom .fb { display: block; height: 26px; line-height: 26px; padding: 0 8px; border: 0; background: transparent; color: var(--body); border-radius: 10px; }
  .bottom .fb:hover:not(:disabled) { background: var(--hover); color: var(--ink); }
  .seg { display: inline-flex; border: 0; box-shadow: var(--sheen), var(--elev-1); border-radius: 10px; overflow: hidden; }
  .seg button { display: grid; place-items: center; width: 26px; height: 22px; padding: 0; border: 0; border-radius: 0; background: transparent; color: var(--muted); }
  .seg button.on { background: var(--selected); color: var(--ink); }
  .seg button:hover:not(:disabled):not(.on) { background: var(--hover); color: var(--ink); }
</style>
