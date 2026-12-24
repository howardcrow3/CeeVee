<script lang="ts">
  // Where CeeVee's AI runs: on this computer or Turtle AI cloud. There is no "off", since AI is what
  // CeeVee does. Used by the setup step and by Settings, AI, which save the same stored choice.
  import { ai, saveAi } from '$lib/ai-ui.svelte';
  import { CEEVEE_PLAN } from '$lib/ai';
  import { modelDownload as md } from '$lib/downloads.svelte';
  import { sizeText } from '$lib/models';
  import CloudConsent from './CloudConsent.svelte';

  let { setup = false }: { setup?: boolean } = $props();

  let consentOpen = $state(false);
  let saving = $state(false);
  let s = $derived(ai.view?.settings ?? null);
  let cloud = $derived(s?.engine === 'cloud' && s.consented);

  async function pick(engine: 'local' | 'cloud') {
    if (!s || saving) return;
    if (engine === 'cloud' && !s.consented) {
      consentOpen = true;
      return;
    }
    saving = true;
    await saveAi({ ...s, engine, chosen: true });
    saving = false;
  }

  async function accepted() {
    if (!s) return;
    saving = true;
    await saveAi({ ...s, engine: 'cloud', consented: true, chosen: true });
    saving = false;
  }

  async function declined() {
    if (!s) return;
    if (s.engine !== 'local' || !s.chosen) await saveAi({ ...s, engine: 'local', chosen: true });
  }

  async function setHide(hide: boolean) {
    if (!s) return;
    await saveAi({ ...s, hide_contact: hide });
  }
</script>

{#if s}
  <div class="choices" role="radiogroup" aria-label="Where CeeVee's AI runs">
    <button type="button" role="radio" aria-checked={!cloud} class="choice" class:sel={!cloud} onclick={() => pick('local')} disabled={saving}>
      <span class="radio" aria-hidden="true"></span>
      <span class="text">
        <b>On this computer <span class="tag ok">Private</span></b>
        <span>Your resume never leaves your computer and it works offline. Good for scoring jobs; writing is plainer and slower.</span>
      </span>
      <span class="side">Free{md.model ? ` · ${sizeText(md.model.size_mb)} download` : ''}</span>
    </button>
    <button type="button" role="radio" aria-checked={cloud} class="choice" class:sel={cloud} onclick={() => pick('cloud')} disabled={saving}>
      <span class="radio" aria-hidden="true"></span>
      <span class="text">
        <b>Turtle AI cloud <span class="tag">100 free credits</span></b>
        <span>Noticeably stronger resumes and cover letters, in seconds. Your resume and the job listing are sent for each request and not kept.</span>
      </span>
      <span class="side">Free trial, then {CEEVEE_PLAN.monthly}/mo</span>
    </button>
  </div>
  <label class="check">
    <input type="checkbox" checked={s.hide_contact} onchange={(e) => setHide(e.currentTarget.checked)} />
    Hide my phone number and home address from anything sent to the cloud
  </label>
  {#if cloud}
    <p class="note" role="status">The free credits cover one job application: a tailored resume and a cover letter. CeeVee also installs the local AI in the background, so it keeps working on this computer when the credits run out, and says when it switches.</p>
  {/if}
  {#if setup}<p class="note">You can change this any time in Settings, AI.</p>{/if}
  {#if ai.error}<p role="alert">{ai.error}</p>{/if}
  <CloudConsent bind:open={consentOpen} hideContact={s.hide_contact} onaccept={accepted} ondecline={declined} />
{:else if ai.error}
  <p role="alert">{ai.error}</p>
{/if}

<style>
  .choices { display: flex; flex-direction: column; gap: 10px; }
  .choice { all: unset; box-sizing: border-box; display: grid; grid-template-columns: auto minmax(0, 1fr) auto; gap: 12px; align-items: start;
    background: var(--surface); border: 0; box-shadow: var(--sheen), var(--elev-1); border-radius: 18px; padding: 14px 16px; cursor: pointer; color: var(--body); }
  .choice:hover:not(:disabled) { background: var(--surface); border-color: var(--border-control); }
  .choice.sel { border: 2px solid var(--accent); padding: 13px 15px; }
  .choice:focus-visible { outline: 2px solid var(--focus-ring); outline-offset: 2px; }
  .choice:disabled { opacity: 0.6; cursor: default; }
  .radio { width: 14px; height: 14px; border-radius: 50%; border: 1.5px solid var(--control); margin-top: 2px; display: grid; place-items: center; }
  .sel .radio { border-color: var(--ink); }
  .sel .radio::after { content: ''; width: 7px; height: 7px; border-radius: 50%; background: var(--ink); }
  .text { display: flex; flex-direction: column; gap: 4px; font-size: 13px; }
  .text b { font-size: 14px; font-weight: 600; color: var(--ink); display: flex; gap: 8px; align-items: center; flex-wrap: wrap; }
  .side { font-size: 12.5px; color: var(--muted); white-space: nowrap; }
  .tag { font-size: 11.5px; font-weight: 500; padding: 1px 8px; border-radius: var(--r-pill); background: var(--accent-soft); color: var(--ink); }
  .tag.ok { background: var(--selected); }
  .check { display: flex; gap: 8px; align-items: center; font-size: 13px; cursor: pointer; }
  .check input { accent-color: var(--ink); }
  p { margin: 0; }
  .warn { padding: 8px 12px; border-radius: 14px; background: var(--accent-soft); color: var(--ink); font-size: 13px; }
  @media (max-width: 560px) { .choice { grid-template-columns: auto minmax(0, 1fr); } .side { grid-column: 2; } }
</style>
