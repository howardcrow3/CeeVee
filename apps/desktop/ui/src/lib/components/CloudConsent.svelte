<script lang="ts">
  /* global HTMLDialogElement */
  // Shown the first time Turtle AI cloud is picked, in setup or in Settings. It says what is sent and
  // what never is, and keeping AI on this computer is an equal choice.
  import { commands } from '$lib/bindings';

  let {
    open = $bindable(false),
    hideContact = true,
    onaccept,
    ondecline
  }: { open?: boolean; hideContact?: boolean; onaccept: () => void; ondecline?: () => void } = $props();

  let dialog: HTMLDialogElement | undefined = $state();
  let decided = false;

  $effect(() => {
    if (!dialog) return;
    if (open && !dialog.open) {
      decided = false;
      dialog.showModal();
    } else if (!open && dialog.open) dialog.close();
  });

  function accept() {
    decided = true;
    open = false;
    onaccept();
  }
  function decline() {
    decided = true;
    open = false;
    ondecline?.();
  }
  function closed() {
    // Escape counts as keeping it on this computer.
    if (!decided) ondecline?.();
    open = false;
  }
</script>

<dialog bind:this={dialog} onclose={closed} aria-labelledby="cc-title">
  <h2 id="cc-title">Use Turtle AI cloud in CeeVee?</h2>
  <p>CeeVee will send only what each feature needs to High Turtle's AI service on Amazon Web Services in the US. Replies come straight back and nothing is kept.</p>
  <div class="two">
    <div>
      <b>Sent when you use a cloud feature</b>
      <ul>
        <li>Your resume or profile</li>
        <li>The job listing</li>
        <li>Your message or practice answer</li>
      </ul>
    </div>
    <div>
      <b>Never sent</b>
      <ul>
        {#if hideContact}<li>The phone number and street address on your profile</li>{/if}
        <li>Email sign-ins and passwords</li>
        <li>Files on your computer</li>
        <li>Anything for features you keep local</li>
      </ul>
    </div>
  </div>
  {#if hideContact}<p class="note">CeeVee also hides other phone numbers and street addresses it recognises in your resume, but it can't catch every format, so check your resume if that matters to you.</p>{/if}
  <p class="note">Turtle AI cloud starts with 100 free credits, enough for one job application: a tailored resume and a cover letter. After that it comes with Turtle AI for CeeVee ($4.97 a month), or with Golden's Turtle AI if you have it. When credits run out, CeeVee uses this computer until the month resets.</p>
  <div class="actions">
    <button class="ghost" onclick={decline}>Keep it on this computer</button>
    <button class="primary" onclick={accept}>Turn on cloud AI</button>
  </div>
  <p class="note small">You can switch back any time in Settings, AI. <button class="link" onclick={() => commands.openInfoPage('privacy')}>Read the privacy notice</button></p>
</dialog>

<style>
  dialog { width: min(540px, calc(100vw - 32px)); border: 0; box-shadow: var(--sheen), var(--elev-1); background: var(--paper); color: var(--body);
    padding: 24px; border-radius: 18px; box-shadow: var(--shadow-pop); }
  dialog[open] { display: flex; flex-direction: column; gap: 12px; }
  dialog::backdrop { background: rgb(28 28 28 / 0.45); }
  h2 { margin: 0; font-size: 17px; color: var(--ink); }
  p { margin: 0; }
  .two { display: grid; grid-template-columns: 1fr 1fr; gap: 12px; }
  .two div { background: var(--surface); border: 0; box-shadow: var(--sheen), var(--elev-1); border-radius: 14px; padding: 12px; }
  .two b { display: block; font-size: 12.5px; font-weight: 500; color: var(--ink); margin-bottom: 6px; }
  .two ul { margin: 0; padding-left: 16px; font-size: 12.5px; display: flex; flex-direction: column; gap: 2px; }
  .note { font-size: 13px; }
  .small { font-size: 12.5px; }
  .actions { display: flex; justify-content: flex-end; gap: 8px; flex-wrap: wrap; }
  @media (max-width: 520px) { .two { grid-template-columns: 1fr; } }
</style>
