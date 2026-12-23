<script lang="ts">
  import { plainError } from '$lib/errors';
  import { onMount } from 'svelte';
  import { commands, type ExtensionView } from '$lib/bindings';

  // `embedded` drops the heading and intro, for the setup wizard. `onstate` reports the status.
  let { embedded = false, onstate }: { embedded?: boolean; onstate?: (connected: boolean) => void } = $props();

  let view = $state<ExtensionView | null>(null);
  let error = $state('');
  let folder = $state('');

  /** What to tell the person, in the order a problem is most likely. */
  type State = 'off' | 'none' | 'quiet' | 'connected';
  const FRESH_SECS = 300;
  let phase = $derived.by<State>(() => {
    if (!view || !view.running) return 'off';
    if (view.connected === 0) return 'none';
    const seen = view.last_seen_secs;
    return seen != null && seen < FRESH_SECS ? 'connected' : 'quiet';
  });
  let headline = $derived(
    phase === 'off'
      ? 'Not available'
      : phase === 'none'
        ? 'Not connected'
        : phase === 'quiet'
          ? 'Paired, but your browser has not checked in'
          : 'Connected'
  );
  let detail = $derived(
    phase === 'off'
      ? 'CeeVee could not start its local connection. Restart CeeVee and try again.'
      : phase === 'none'
        ? 'No browser is set up yet. Follow the steps below.'
        : phase === 'quiet'
          ? 'Click the CeeVee icon in your browser to check in. If it says it is not connected, connect it again.'
          : `Your browser checked in ${ago(view?.last_seen_secs ?? 0)}. You are ready to apply.`
  );

  $effect(() => onstate?.(phase === 'connected'));

  function ago(s: number): string {
    if (s < 10) return 'just now';
    if (s < 60) return `${s} seconds ago`;
    return `${Math.round(s / 60)} minutes ago`;
  }
  async function openFolder() {
    error = '';
    const r = await commands.extensionOpenFolder();
    if (r.status === 'error') error = plainError(r.error).text;
    else folder = r.data;
  }
  async function openStore() {
    const r = await commands.extensionOpenStore();
    if (r.status === 'error') error = plainError(r.error).text;
  }

  async function load() {
    try {
      view = await commands.extensionStatus();
    } catch {
      // Running outside the desktop app: nothing to show.
    }
  }
  async function approve() {
    if (!view) return;
    error = '';
    const r = await commands.extensionApprove(view.pending_id);
    if (r.status === 'error') error = plainError(r.error).text;
    await load();
  }
  async function deny() {
    if (!view) return;
    await commands.extensionDeny(view.pending_id);
    await load();
  }
  async function disconnect() {
    await commands.extensionDisconnectAll();
    await load();
  }

  onMount(() => {
    load();
    // eslint-disable-next-line no-undef
    const t = setInterval(load, 2000);
    // eslint-disable-next-line no-undef
    return () => clearInterval(t);
  });
</script>

{#if view}
  <section>
    {#if !embedded}
      <h2>Browser extension</h2>
      <p>
        The CeeVee extension fills in job application forms in your own browser, using your profile,
        resume and cover letter. It never presses Submit, and it only talks to CeeVee on this computer.
      </p>
    {/if}

    <div class="status" class:ok={phase === 'connected'} role="status">
      <strong>{headline}</strong>
      <span>{detail}</span>
    </div>

    {#if view.pending_id}
      <div class="ask" role="alert">
        <span><strong>{view.pending_browser || 'A browser'}</strong> wants to connect to CeeVee.</span>
        <span class="row">
          <button class="ghost" onclick={deny}>Not now</button>
          <button class="primary" onclick={approve}>Connect</button>
        </span>
      </div>
    {/if}
    {#if error}<p role="alert">{error}</p>{/if}

    {#if phase !== 'connected'}
      <h3>Set it up</h3>
      <ol class="steps">
        <li>
          <strong>Install the extension in Chrome, Edge or Brave.</strong>
          {#if view.store_url}
            <div class="row">
              <button onclick={openStore}>Install from the Chrome Web Store</button>
            </div>
          {:else}
            <span>
              It is not in the Chrome Web Store yet, so load it yourself (about a minute). Press
              the button to open the extension's folder. Then in your browser open
              <code>chrome://extensions</code>, turn on <strong>Developer mode</strong>, press
              <strong>Load unpacked</strong> and pick that folder.
            </span>
            <div class="row">
              <button onclick={openFolder}>Open the extension folder</button>
            </div>
            {#if folder}<span class="path">{folder}</span>{/if}
          {/if}
        </li>
        <li>
          <strong>Connect it to CeeVee.</strong>
          <span>
            Click the CeeVee icon in your browser's toolbar (the puzzle piece menu lists it) and press
            <em>Connect to CeeVee</em>. Then press <em>Connect</em> here to approve that browser.
            Keep this window open.
          </span>
        </li>
      </ol>
    {/if}

    <h3>How it works</h3>
    <ol class="steps">
      <li><strong>Apply as usual.</strong> <span>Open a job's application page in your browser. It works on every job system CeeVee knows, such as Greenhouse, Lever, Workday, Workable and iCIMS.</span></li>
      <li><strong>Press “Fill with CeeVee”</strong> <span>at the bottom right of the page. If it is not there, click the CeeVee icon in the toolbar and press “Fill this page”. It fills the form from your profile and attaches your tailored resume and cover letter.</span></li>
      <li><strong>Check it, then press Submit yourself.</strong> <span>CeeVee never submits for you.</span></li>
      <li><strong>CeeVee keeps track.</strong> <span>The application shows up in Applications.</span></li>
    </ol>

    {#if view.running && view.connected > 0}
      <p class="muted">
        {view.connected === 1 ? '1 browser is connected.' : `${view.connected} browsers are connected.`}
      </p>
      <div class="row">
        <button class="ghost" onclick={load}>Check again</button>
        <button class="ghost" onclick={disconnect}>Disconnect all browsers</button>
      </div>
    {/if}
  </section>
{/if}

<style>
  .ask { display: flex; justify-content: space-between; gap: 16px; align-items: baseline; border: 0; box-shadow: var(--sheen), var(--elev-1); background: var(--surface); padding: 12px 16px; margin: 8px 0; }
  .status { border: 0; box-shadow: var(--sheen), var(--elev-1); background: var(--surface); padding: 12px 16px; margin: 12px 0; display: grid; gap: 2px; }
  .status.ok { border-color: var(--ok, #2f7d4f); }
  .steps { padding-left: 20px; display: grid; gap: 12px; }
  .steps li { display: grid; gap: 6px; }
  .path { font-family: var(--mono, monospace); font-size: 12px; word-break: break-all; }
  .muted { color: var(--text-2, inherit); }
  h3 { margin: 20px 0 8px; }
  .row { display: flex; gap: 8px; flex-shrink: 0; }
</style>
