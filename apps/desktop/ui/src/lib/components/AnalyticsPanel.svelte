<script lang="ts">
  import { plainError } from '$lib/errors';
  import { onMount } from 'svelte';
  import { commands, type AnalyticsView } from '$lib/bindings';
  import { sentSummary, shouldAsk, whyLine } from '$lib/analytics';

  /** `ask` is the accept-the-terms step at first run; `settings` describes the usage statistics. */
  let { mode }: { mode: 'ask' | 'settings' } = $props();

  let view = $state<AnalyticsView | null>(null);
  let error = $state('');

  async function load() {
    try {
      const r = await commands.analyticsStatus();
      if (r.status === 'ok') view = r.data;
    } catch {
      // Running outside the desktop app: nothing to show.
    }
  }
  async function accept() {
    error = '';
    const r = await commands.setAnalyticsConsent(true);
    if (r.status === 'ok') await load();
    else error = plainError(r.error).text;
  }
  async function open(which: 'terms' | 'privacy') {
    const r = await commands.openInfoPage(which);
    if (r.status !== 'ok') error = plainError(r.error).text;
  }

  onMount(load);
</script>

{#if mode === 'ask' && shouldAsk(view)}
  <div class="overlay">
    <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="terms-title">
      <h2 id="terms-title">Before you start</h2>
      <p>By using CeeVee you agree to the CeeVee terms of use and the Turtlebox terms.</p>
      <p>{sentSummary} {whyLine}</p>
      {#if error}<p role="alert">{error}</p>{/if}
      <div class="row">
        <button class="ghost" onclick={() => open('terms')}>Read the terms</button>
        <button class="ghost" onclick={() => open('privacy')}>Privacy notice</button>
        <button onclick={accept}>Accept and continue</button>
      </div>
    </div>
  </div>
{:else if mode === 'settings' && view}
  <section>
    <h2>Anonymous usage statistics</h2>
    <p>{sentSummary}</p>
    <p>{whyLine}</p>
    {#if error}<p role="alert">{error}</p>{/if}
    <button class="ghost" onclick={() => open('privacy')}>What is sent</button>
  </section>
{/if}

<style>
  .overlay { position: fixed; inset: 0; background: rgba(0, 0, 0, 0.35); display: grid; place-items: center; z-index: 100; }
  .dialog { max-width: 520px; border: 0; box-shadow: var(--sheen), var(--elev-1); background: var(--surface); padding: 20px 24px; }
  .row { display: flex; gap: 8px; justify-content: flex-end; flex-wrap: wrap; }
</style>
