<script lang="ts">
  // Settings, AI: the permanent home of the AI choice made in setup, the per-feature switches with
  // their credit costs, "hide contact details", the credit meter and the add-on offer.
  import { onMount } from 'svelte';
  import { commands, type AiCheck_Serialize as AiCheck, type Feature } from '$lib/bindings';
  import { ai, loadAi, saveAi } from '$lib/ai-ui.svelte';
  import { CEEVEE_PLAN, costText, creditWarning, meterPercent, meterText, offerAddOn, planName, setFeature, usesCloud } from '$lib/ai';
  import AiChoice from './AiChoice.svelte';
  import LocalAiPanel from './LocalAiPanel.svelte';

  let check = $state<AiCheck | null>(null);
  let checking = $state(false);
  let s = $derived(ai.view?.settings ?? null);
  let cloudOn = $derived(s?.engine === 'cloud' && s.consented);
  let status = $derived(check?.status ?? ai.view?.status ?? null);
  let warning = $derived(creditWarning(status?.credits));

  async function runCheck() {
    checking = true;
    try {
      const r = await commands.aiCheck();
      if (r.status === 'ok') check = r.data;
    } catch {
      check = null;
    }
    checking = false;
  }

  async function toggle(feature: Feature, cloud: boolean) {
    if (s) await saveAi(setFeature(s, feature, cloud));
  }

  $effect(() => {
    if (cloudOn) runCheck();
  });

  onMount(loadAi);
</script>

<section>
  <h2>Where the AI runs</h2>
  <p class="note">Used to tailor resumes, write cover letters, score jobs, practice interviews and chat.</p>
  <AiChoice />
</section>

{#if s && cloudOn}
  <section>
    <h3>Use the cloud for</h3>
    <ul class="rows">
      {#each ai.view?.features ?? [] as f (f.feature)}
        <li>
          <span class="l"><b>{f.label}</b><small>{f.sends} · {costText(f)}</small></span>
          <span class="seg" role="group" aria-label={f.label}>
            <button type="button" class:on={!usesCloud(s, f.feature)} aria-pressed={!usesCloud(s, f.feature)} onclick={() => toggle(f.feature, false)}>Local</button>
            <button type="button" class:on={usesCloud(s, f.feature)} aria-pressed={usesCloud(s, f.feature)} onclick={() => toggle(f.feature, true)}>Cloud</button>
          </span>
        </li>
      {/each}
    </ul>
    <p class="note">One credit is a tenth of a cent of AI time. CeeVee shows the cost before it sends anything over 10 credits.</p>
  </section>

  <section class="card">
    {#if status?.credits}
      <div class="meta"><b>Cloud credits this month</b><span>{meterText(status.credits)}</span></div>
      <div class="meter" role="progressbar" aria-label="Cloud credits used" aria-valuenow={meterPercent(status.credits)} aria-valuemin="0" aria-valuemax="100">
        <i style:width={`${meterPercent(status.credits)}%`}></i>
      </div>
      <div class="meta"><span>{planName(status.plan)}{status.plan === 'turtle-ai' ? ' · shared with Golden on this account' : ''}</span><span>When credits run out, AI switches to this computer</span></div>
    {:else if checking}
      <p class="note">Checking Turtle AI cloud…</p>
    {:else if !ai.view?.licensed}
      <p class="note">Turtle AI cloud needs an activated CeeVee license. Activate one in Settings, General, and the cloud starts with 50 free credits.</p>
    {/if}
    {#if warning}<p class="banner">{warning}</p>{/if}
    {#if check?.problem}
      <p class="banner info"><span>{check.problem} CeeVee uses this computer meanwhile.</span><button class="ghost" onclick={runCheck} disabled={checking}>Check again</button></p>
    {/if}
  </section>

  {#if status && offerAddOn(status)}
    <section class="card">
      <h3>Add Turtle AI for CeeVee</h3>
      <p class="note">{status.plan === 'trial' ? 'You are on the free trial credits.' : 'Your free cloud credits are used.'} Keep the cloud with Turtle AI for CeeVee: 1,000 credits a month for {CEEVEE_PLAN.monthly} a month or {CEEVEE_PLAN.yearly} a year. Cancel any time and AI keeps working on this computer.</p>
      <p class="note">Already have Golden with Turtle AI? It covers CeeVee too. Buy with the same email and it shows up here.</p>
      <div><button onclick={() => commands.openTurtleAiPage()}>See Turtle AI plans</button></div>
    </section>
  {/if}
{/if}

<LocalAiPanel />

<style>
  section { display: flex; flex-direction: column; gap: 12px; }
  h2, h3 { margin: 0; }
  h3 { font-size: 14px; }
  p { margin: 0; }
  .rows { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; }
  .rows li { display: flex; justify-content: space-between; align-items: center; gap: 12px; padding: 8px 0; flex-wrap: wrap; }
  .rows li + li { border-top: 1px solid var(--grid); }
  .l { display: flex; flex-direction: column; min-width: 0; flex: 1; }
  .l b { font-weight: 500; color: var(--ink); font-size: 13px; }
  .l small { color: var(--body); font-size: 12px; }
  .seg { display: inline-flex; border: 0; box-shadow: var(--sheen), var(--elev-1); border-radius: 10px; overflow: hidden; }
  .seg button { border: 0; border-radius: 0; background: var(--surface); color: var(--body); min-height: 24px; }
  .seg button + button { border-left: 1px solid var(--line); }
  .seg button.on { background: var(--ink); color: var(--on-ink); }
  .seg button:hover:not(:disabled):not(.on) { background: var(--hover); color: var(--ink); }
  .card { border: 0; box-shadow: var(--sheen), var(--elev-1); background: var(--surface); border-radius: 18px; padding: 14px 16px; gap: 10px; }
  .meta { display: flex; justify-content: space-between; flex-wrap: wrap; gap: 8px; font-size: 12.5px; font-variant-numeric: tabular-nums; }
  .meta b { color: var(--ink); font-weight: 500; }
  .meter { height: 8px; border-radius: var(--r-pill); background: var(--hover); overflow: hidden; }
  .meter i { display: block; height: 100%; background: var(--accent); }
  .banner { display: flex; gap: 12px; align-items: center; justify-content: space-between; flex-wrap: wrap; padding: 8px 12px; border-radius: 14px;
    background: var(--accent-soft); color: var(--ink); font-size: 13px; }
  .banner.info { background: var(--hover); color: var(--body); }
</style>
