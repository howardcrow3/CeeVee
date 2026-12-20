<script lang="ts">
  import { plainError } from '$lib/errors';
  import { onMount } from 'svelte';
  import { resolve } from '$app/paths';
  import { commands, type FoundJob, type MailAccountLine } from '$lib/bindings';
  import { googleAccount, foundTitle, foundStatusWord } from '$lib/inbox';
  import { stepStates, progressWord, companiesOf, foundCelebration, keptSummary, type StepId } from '$lib/onboarding';
  import { chatPane, toggleChatPane, openChatOnce } from '$lib/chat-ui.svelte';
  import { modelDownload as md } from '$lib/downloads.svelte';
  import { sizeText } from '$lib/models';
  import AiChoice from '$lib/components/AiChoice.svelte';
  import { ai, loadAi } from '$lib/ai-ui.svelte';
  import { aiStepDone, cloudReady } from '$lib/ai';
  import { acceptTerms, syncTerms, termsAccepted, termsPoints } from '$lib/terms';
  import GoogleSignIn from '$lib/components/GoogleSignIn.svelte';
  import ResumeImport from '$lib/components/ResumeImport.svelte';
  import ExtensionPanel from '$lib/components/ExtensionPanel.svelte';
  import TbStageBars from '$lib/turtlebox/TbStageBars.svelte';
  import TbLaterCard from '$lib/turtlebox/TbLaterCard.svelte';
  import TbRevealedSoFar from '$lib/turtlebox/TbRevealedSoFar.svelte';
  import { setup, setLater, finishSetup } from '$lib/setup-ui.svelte';

  let accounts = $state<MailAccountLine[]>([]);
  let hasJobType = $state(false);
  let resumeSaved = $state(false);
  let termsDone = $state(termsAccepted());
  let agreed = $state(false);
  let started = false;
  // The browser extension step is optional, so it is not one of the counted steps.
  let extConnected = $state(false);
  const later = (k: string) => setup.later.includes(k);
  const extSkipped = $derived(later('extension'));

  // Step 1 payoff
  let found = $state<FoundJob[]>([]);
  let keptCount = $state<number | null>(null);
  let keepingAll = $state(false);
  let scanning = $state(false);
  let scanned = $state(false);
  let scanError = $state('');

  // Step 2 payoff

  // The components download in the background, so the step counts as done once they are installing.
  const componentsOnTheWay = $derived(!!md.model?.installed || !!md.progress?.running);
  const componentsDone = $derived(!!md.model?.installed);

  const done = $derived<Record<StepId, boolean>>({
    terms: termsDone,
    gmail: googleAccount(accounts) !== undefined,
    model: aiStepDone(ai.view?.settings ?? null, ai.view?.licensed ?? false, componentsOnTheWay),
    jobtype: hasJobType,
    resume: resumeSaved
  });
  const lockReason = 'Accept the license terms in step 1 to unlock this step';
  // "Do it later" counts as an answer: it never blocks a stage, and it keeps a way back.
  const answered = $derived<Record<StepId, boolean>>({ ...done, gmail: done.gmail || later('gmail'), resume: done.resume || later('resume'), jobtype: done.jobtype || later('jobtype') });
  const steps = $derived(stepStates(answered));
  const stage1Done = $derived(answered.terms && answered.model && answered.gmail && answered.resume);
  const stage = $derived(!stage1Done ? 1 : !answered.jobtype ? 2 : 3);
  const stages = [
    { n: 1, title: 'Bring in your story' },
    { n: 2, title: 'Choose what to look for' },
    { n: 3, title: 'Start searching' }
  ];
  const laterItems = $derived(
    [
      { key: 'gmail', title: 'Sign in with Gmail', stage: 1 },
      { key: 'resume', title: 'Add your resume', stage: 1 },
      { key: 'jobtype', title: 'Add a job type', stage: 2 },
      { key: 'extension', title: 'Add the Chrome extension', stage: 3 }
    ].filter((i) => later(i.key))
  );
  const foundTotal = $derived(found.length + (keptCount ?? 0));
  const revealed = $derived([
    ...(stage1Done ? [{ n: 1, name: 'Your story', line: `${foundTotal === 1 ? '1 job' : `${foundTotal} jobs`} from your mail, resume ${done.resume ? 'read' : 'left for later'}` }] : []),
    ...(stage1Done && answered.jobtype ? [{ n: 2, name: 'What you look for', line: hasJobType ? 'Job types ready to search' : 'Job types left for later' }] : []),
    ...(setup.finished ? [{ n: 3, name: 'Searching', line: extConnected ? 'Chrome extension connected' : 'Ready to search' }] : [])
  ]);
  function openLater(k: string) {
    setLater(k, false);
    document.getElementById(`step-${k}`)?.scrollIntoView({ block: 'nearest' });
  }
  function openStage(n: number) {
    document.getElementById(`stage-${n}`)?.scrollIntoView({ block: 'nearest' });
  }
  const stateOf = (id: StepId) => steps.find((s) => s.id === id)?.state ?? 'todo';
  // Without an activated license the cloud can't answer, so the local download stays on offer.
  const cloud = $derived(cloudReady(ai.view?.settings ?? null, ai.view?.licensed ?? false));
  const allDone = $derived(done.gmail && done.model && done.jobtype && done.resume);

  // Choosing the cloud in this wizard makes a download we started unnecessary.
  $effect(() => {
    if (started && cloud && md.progress?.running) {
      started = false;
      void md.cancel();
    }
  });

  async function loadAccounts() {
    const r = await commands.listMailAccounts();
    if (r.status === 'ok') accounts = r.data;
  }

  async function loadFound() {
    const r = await commands.listFoundJobs();
    if (r.status === 'ok') found = r.data;
  }

  /** After sign-in: read recent mail, then list the jobs it turned up. */
  async function scan() {
    scanning = true;
    scanError = '';
    try {
      const r = await commands.syncMail();
      if (r.status !== 'ok') scanError = plainError(r.error).text;
      await loadFound();
      scanned = true;
    } catch (e) {
      scanError = String(e);
    } finally {
      scanning = false;
    }
  }

  async function onSignedIn() {
    await loadAccounts();
    if (done.gmail && !scanned && !scanning) await scan();
  }

  async function decide(j: FoundJob, keep: boolean) {
    const r = keep ? await commands.confirmFoundJob(j.application_id) : await commands.dismissFoundJob(j.application_id);
    if (r.status === 'ok') found = found.filter((f) => f.application_id !== j.application_id);
    else scanError = plainError(r.error).text;
  }

  /** Keep every job still waiting. Jobs already marked Not mine are gone from the list, so they stay out. */
  async function keepAll() {
    keepingAll = true;
    try {
      const r = await commands.confirmAllFoundJobs();
      if (r.status === 'ok') {
        keptCount = r.data;
        found = [];
      } else scanError = plainError(r.error).text;
    } finally {
      keepingAll = false;
    }
  }

  async function accept(e: MouseEvent) {
    const from = e.currentTarget as HTMLElement;
    acceptTerms();
    termsDone = true;
    await startComponents(from);
  }

  /** Start installing the components right away, in the background, unless the cloud already covers the AI. */
  async function startComponents(from?: HTMLElement | null) {
    await Promise.all([loadAi(), md.load()]);
    if (cloud || !md.model || md.model.installed || md.progress?.running) return;
    await md.start(from);
    started = true;
  }

  async function loadJobTypes() {
    const r = await commands.listCategories();
    if (r.status === 'ok') hasJobType = r.data.length > 0;
  }

  function readTerms() {
    void commands.openInfoPage('terms');
  }

  function turnOnChat() {
    if (!chatPane.open) toggleChatPane();
  }

  // Chat switches itself on as soon as the cloud is chosen or the local components are installed.
  const aiReady = $derived(termsDone && done.model && (cloud || componentsDone));
  $effect(() => {
    if (aiReady) openChatOnce();
  });

  function finish() {
    finishSetup();
  }

  onMount(async () => {
    // The data folder remembers the terms across updates; check it before showing step 1 as open.
    if (!termsDone && (await syncTerms())) termsDone = true;
    loadAi();
    void loadJobTypes();
    if (termsDone) void startComponents();
    else document.getElementById('terms-step')?.scrollIntoView({ block: 'nearest' });
    await loadAccounts();
    if (done.gmail) await loadFound();
  });
</script>

<span class="label">Welcome</span>
<h1>Get CeeVee working for you</h1>
<p class="note">A few quick steps. Each one gives you something back right away. {progressWord(answered)}.</p>

<div class="bars"><TbStageBars {stages} current={stage} done={setup.finished} /></div>
{#if !termsDone}
  <p class="lock" role="status">The steps below unlock once you accept the license terms in step 1.</p>
{/if}
<ol class="steps">
  <li class="stagehead" id="stage-1"><h2>Stage 1 · Bring in your story</h2><p class="note">Import first: your mail and your resume fill in most of CeeVee for you.</p></li>
  <li class="step" data-state={stateOf('terms')} id="terms-step">
    <header><span class="num">{done.terms ? '✓' : '1'}</span><h2>Review the license terms</h2></header>
    {#if done.terms}
      <p class="note">You accepted the terms. You can read them any time from About in Settings.</p>
    {:else}
      <ul class="plain terms">
        {#each termsPoints as t (t.title)}<li><span><b>{t.title}.</b> {t.text}</span></li>{/each}
      </ul>
      <p class="note"><button type="button" class="ghost" onclick={readTerms}>Read the full terms</button></p>
      <label class="agree"><input type="checkbox" bind:checked={agreed} /> I have read and accept the license terms</label>
      <div class="row"><button onclick={accept} disabled={!agreed} title={agreed ? '' : 'Tick the box to say you accept the terms'}>Accept and continue</button></div>
    {/if}
  </li>

  <li class="step" data-state={stateOf('model')} inert={!termsDone} data-reason={termsDone ? undefined : lockReason}>
    <header><span class="num">{done.model ? '✓' : '2'}</span><h2>Choose where CeeVee writes and scores</h2></header>
    <p>CeeVee tailors your resume to each job, drafts cover letters and scores how well a listing fits you. Choose where that happens.</p>
    <AiChoice setup />
    {#if !cloud}
      {#if componentsDone}
        <p class="note" role="status">The additional components are installed.</p>
      {:else if md.progress?.error || md.loadError}
        <p role="alert">{md.progress?.error || md.loadError}</p>
        <div class="row"><button onclick={(e) => md.start(e.currentTarget)}>Try the install again</button></div>
      {:else if md.progress?.running}
        <p class="note" role="status">Installing additional components in the background. Carry on with the next steps; progress is under the download button at the top right.</p>
      {:else if md.model}
        <div class="row"><button onclick={(e) => md.start(e.currentTarget)}>Install components ({sizeText(md.model.size_mb)})</button></div>
      {/if}
    {/if}
    {#if done.model && termsDone}
      <div class="payoff" role="status">
        <strong>🎉 {cloud ? 'Turtle AI cloud is on.' : componentsDone ? 'The local AI is ready.' : 'The local AI is on its way.'}</strong>
        {#if aiReady}
          <p><strong>Chat is ready.</strong> Ask CeeVee about your jobs and applications from any page.</p>
          {#if !chatPane.open}
            <div class="row"><button onclick={turnOnChat}>Open chat</button></div>
          {/if}
        {:else}
          <p>Chat will be ready as soon as the install finishes.</p>
        {/if}
      </div>
    {/if}
  </li>

  <li class="step" id="step-gmail" data-state={stateOf('gmail')} inert={!termsDone} data-reason={termsDone ? undefined : lockReason}>
    <header><span class="num">{done.gmail ? '✓' : '3'}</span><h2>Sign in with Gmail</h2></header>
    <p>CeeVee reads your recent mail for recruiter and employer messages, and fills in the jobs you are already working on. Read-only: it never sends, changes or deletes anything.</p>
    <GoogleSignIn onchange={onSignedIn} />
    <p class="note">You can also add any email account in Settings.</p>
    {#if !done.gmail && !later('gmail')}<div class="row"><button class="ghost" onclick={() => setLater('gmail', true)}>Do it later</button></div>{/if}
    {#if scanning}<p role="status">Looking through your mail for jobs…</p>{/if}
    {#if scanned || found.length || keptCount !== null}
      <div class="payoff" role="status">
        <strong>🎉 {keptCount !== null && !found.length ? keptSummary(keptCount) : foundCelebration(found)}</strong>
        {#if companiesOf(found).length}
          <div class="chips">{#each companiesOf(found) as c (c)}<span class="chip">{c}</span>{/each}</div>
        {/if}
        {#if found.length}
          <div class="row">
            <button onclick={keepAll} disabled={keepingAll} title={keepingAll ? 'Keeping your jobs…' : undefined}>
              Keep all {found.length}
            </button>
            <span class="note">Anything you mark Not mine first stays out.</span>
          </div>
          <ul class="plain">
            {#each found as j (j.application_id)}
              <li>
                <span><b>{foundTitle(j)}</b> <span class="note">{foundStatusWord(j.status)}</span></span>
                <span class="row">
                  <button onclick={() => decide(j, true)}>Keep</button>
                  <button class="ghost" onclick={() => decide(j, false)}>Not mine</button>
                </span>
              </li>
            {/each}
          </ul>
          <p class="note">Kept jobs go on your <a href={resolve('/applications')}>Applications</a> board, and CeeVee watches their companies for new openings.</p>
        {/if}
      </div>
    {/if}
    {#if scanError}<p role="alert">{scanError}</p>{/if}
  </li>

  <li class="step" id="step-resume" data-state={stateOf('resume')} inert={!termsDone} data-reason={termsDone ? undefined : lockReason}>
    <header><span class="num">{done.resume ? '✓' : '4'}</span><h2>Add your resume</h2></header>
    <p>Upload it and CeeVee shows what it found, you pick what goes into your profile, then the AI gives you feedback on it.</p>
    {#if !cloud && !componentsDone}<p class="note" role="status">Reading your resume needs the additional components from step 2. They are still installing; watch the download button at the top right, then come back here.</p>{/if}
    {#if cloud || componentsDone}<ResumeImport onsaved={() => (resumeSaved = true)} />{/if}
    {#if !done.resume && !later('resume')}<div class="row"><button class="ghost" onclick={() => setLater('resume', true)}>Do it later</button></div>{/if}
    {#if done.resume}<div class="row"><a class="button" href={resolve('/profile')}>Review your profile</a><span class="note">Everything CeeVee read is on your Profile page. Check it and fix anything that is off.</span></div>{/if}
  </li>

  <li class="stagehead" id="stage-2"><h2>Stage 2 · Choose what to look for</h2><p class="note">A job type says what you want. CeeVee searches for it and alerts you to new jobs.</p></li>
  <li class="step" id="step-jobtype" data-state={stateOf('jobtype')} inert={!termsDone} data-reason={termsDone ? undefined : lockReason}>
    <header><span class="num">{done.jobtype ? '✓' : '5'}</span><h2>Add a job type</h2></header>
    <p>A job type says what you are looking for, such as a role and level. CeeVee searches for it and alerts you to new jobs.</p>
    <div class="row"><a class="button" href={resolve('/job-types')}>{done.jobtype ? 'Review job types' : 'Add a job type'}</a></div>
    {#if !done.jobtype && !later('jobtype')}<div class="row"><button class="ghost" onclick={() => setLater('jobtype', true)}>Do it later</button></div>{/if}
    <p class="note">Your setup stays here; come back to <a href={resolve('/welcome')}>setup</a> any time.</p>
  </li>

  <li class="stagehead" id="stage-3"><h2>Stage 3 · Start searching</h2><p class="note">One optional extra, then you are ready.</p></li>
  <li class="step" id="step-extension" data-state={extConnected ? 'done' : 'todo'} inert={!termsDone} data-reason={termsDone ? undefined : lockReason}>
    <header><span class="num">{extConnected ? '✓' : '6'}</span><h2>Add the Chrome extension <span class="note">(optional)</span></h2></header>
    <p>Fill in job applications in your own browser with one click. Works in Chrome, Edge and Brave.</p>
    {#if extSkipped && !extConnected}
      <p class="note">Skipped. You can add it any time in Settings, Browser.</p>
      <div class="row"><button class="ghost" onclick={() => setLater('extension', false)}>Set it up now</button></div>
    {:else}
      <ExtensionPanel embedded onstate={(c) => (extConnected = c)} />
      {#if !extConnected}
        <div class="row"><button class="ghost" onclick={() => setLater('extension', true)}>Skip, I don't use Chrome</button></div>
      {/if}
    {/if}
  </li>
</ol>

<div class="sidecards">
  <TbRevealedSoFar seen={revealed} next={revealed.length < 3 ? ['', 'Your story', 'What you look for', 'Searching'][revealed.length + 1] : ''} empty="Finish stage 1 to see what CeeVee found." onopen={openStage} />
  <TbLaterCard items={laterItems} onpick={(i) => openLater(i.key)} />
</div>

<div class="row foot">
  {#if !termsDone}<span class="note">Accept the terms to continue.</span>
  {:else if allDone}<a class="button" href={resolve('/')} onclick={finish}>You are set. Start in chat</a>
  {:else}<a href={resolve('/')} onclick={finish}>Skip for now</a>{/if}
  <span class="note">Next: add a <a href={resolve('/job-types')}>job type</a>, and your LinkedIn <a href={resolve('/network')}>connections</a>.</span>
</div>

<style>
  .steps { display: flex; flex-direction: column; gap: 16px; max-width: 760px; padding: 0; list-style: none; }
  .step { display: flex; flex-direction: column; gap: 10px; border: 0; box-shadow: var(--sheen), var(--elev-1); border-radius: 14px; padding: 16px; background: var(--surface); }
  .step[data-state='todo'] { opacity: 0.6; }
  .step[inert] { opacity: 0.45; }
  .lock { max-width: 760px; margin: 0; padding: 10px 14px; border: 0; box-shadow: var(--sheen), var(--elev-1); border-radius: 14px; background: var(--selected); }
  .step[data-state='current'] { border-color: var(--border-control); }
  header { display: flex; align-items: center; gap: 10px; }
  header h2 { margin: 0; }
  .num { display: inline-flex; align-items: center; justify-content: center; width: 22px; height: 22px; border-radius: 50%; border: 0; box-shadow: var(--sheen), var(--elev-1); font-size: 12px; }
  .step[data-state='done'] .num { background: var(--selected); }
  .row { display: flex; gap: 8px; flex-wrap: wrap; align-items: center; }
  .foot { max-width: 760px; margin-top: 8px; }
  .bars { max-width: 760px; margin: 12px 0; }
  .stagehead { list-style: none; padding: 8px 4px 0; }
  .stagehead h2 { margin: 0; }
  .stagehead p { margin: 2px 0 0; }
  .sidecards { display: grid; grid-template-columns: repeat(auto-fit, minmax(260px, 1fr)); gap: 16px; max-width: 760px; margin-top: 16px; }
  ul.plain { list-style: none; padding: 0; margin: 0; display: flex; flex-direction: column; gap: 8px; }
  ul.plain li { display: flex; justify-content: space-between; gap: 12px; align-items: center; flex-wrap: wrap; }
  .payoff { display: flex; flex-direction: column; gap: 8px; border: 0; box-shadow: var(--sheen), var(--elev-1); border-radius: 14px; padding: 12px 16px; background: var(--selected); }
  .payoff p { margin: 0; }
  ul.terms { gap: 6px; }
  .agree { display: flex; gap: 8px; align-items: center; font-size: 13px; }
  .chips { display: flex; flex-wrap: wrap; gap: 6px; }
  .chip { height: 22px; line-height: 22px; padding: 0 10px; border-radius: var(--r-pill); background: var(--surface); border: 0; box-shadow: var(--sheen), var(--elev-1); font-size: 12px; }
</style>
