<script lang="ts">
  import { tip } from '$lib/tips.svelte';
  import { plainError } from '$lib/errors';
  /* global sessionStorage */
  import { onMount } from 'svelte';
  import { commands, type DocLine, type DocView, type JobDraft, type JobLine } from '$lib/bindings';
  import { defaultPrompt, describeEdit, docTabs, isResume, jobName, kindLabel, shelf, starter, tabBlurb, tabOf, type DocTab } from '$lib/documents';
  import { draftLabel, draftNote } from '$lib/jobs';
  import ResumeReview from '$lib/components/ResumeReview.svelte';
  import ResumeForm from '$lib/components/ResumeForm.svelte';
  import { resolve } from '$app/paths';
  import FormChatBinding from '$lib/components/FormChatBinding.svelte';
  import ImportMenu from '$lib/components/ImportMenu.svelte';
  import ResumeImport from '$lib/components/ResumeImport.svelte';
  import SaveStatus from '$lib/components/SaveStatus.svelte';
  import { Autosave } from '$lib/autosave.svelte';
  import { untrack } from 'svelte';

  let docs = $state<DocLine[]>([]);
  let open = $state<DocView | null>(null);
  let draft = $state('');
  let error = $state('');
  let message = $state('');
  let savedPath = $state('');
  let tab = $state<DocTab>('resume');
  let mode = $state<'view' | 'write' | 'upload'>('view');
  let jobs = $state<JobLine[]>([]);
  let jobId = $state<number | null>(null);
  let prompt = $state('');
  let promptEdited = $state(false);
  let writing = $state(false);
  let jobDraft = $state<JobDraft | null>(null);
  let shelfDocs = $derived(shelf(docs, tab));
  let aiKind = $derived(tab === 'cover_letter' ? 'cover_letter' : 'tailored_resume');
  let jobLabel = $derived.by(() => {
    const j = jobs.find((x) => x.id === jobId);
    return j ? [j.company, j.title].filter(Boolean).join(', ') : '';
  });
  $effect(() => {
    if (!promptEdited) prompt = defaultPrompt(aiKind, jobLabel);
  });
  let loaded = $state(false);
  let asText = $state(false);
  let a4 = $state(false);
  let held = $state<{ proposed: string; flagged: string[] } | null>(null);

  async function loadList() {
    try {
      const r = await commands.listDocuments();
      if (r.status === 'ok') docs = r.data;
      else error = plainError(r.error).text;
    } catch (e) {
      error = `Running outside the desktop app: ${String(e)}`;
    } finally {
      loaded = true;
    }
  }
  onMount(async () => {
    await loadList();
    // Opened from an application's details: show that document.
    let want = 0;
    try {
      want = Number(sessionStorage.getItem('ceevee.openDoc'));
      sessionStorage.removeItem('ceevee.openDoc');
    } catch {
      // No storage: open on the list.
    }
    if (want > 0) {
      const d = docs.find((x) => x.id === want);
      if (d) tab = tabOf(d.kind);
      await pick(want);
    }
    const r = await commands.listJobs().catch(() => null);
    if (r && r.status === 'ok') jobs = r.data;
  });

  function chooseTab(t: DocTab) {
    tab = t;
    mode = 'view';
    open = null;
    jobDraft = null;
    promptEdited = false;
  }

  async function writeIt() {
    if (jobId === null) return;
    error = '';
    writing = true;
    try {
      const r = await commands.draftForJob(jobId, aiKind, promptEdited ? prompt : '');
      if (r.status === 'ok') jobDraft = r.data;
      else error = plainError(r.error).text;
    } finally {
      writing = false;
    }
  }

  async function keepDraft() {
    if (!jobDraft || jobId === null) return;
    const r = await commands.saveJobDraft(jobId, jobDraft.kind, jobDraft.content);
    if (r.status === 'ok') {
      jobDraft = null;
      mode = 'view';
      await loadList();
      await pick(r.data);
    } else error = plainError(r.error).text;
  }

  async function startBlank() {
    error = '';
    const kind = tab === 'resume' ? 'base_resume' : tab;
    const r = await commands.createDocument(kind, tab === 'resume' ? 'My resume' : 'Untitled', starter(kind));
    if (r.status === 'ok') {
      await loadList();
      await pick(r.data);
    } else error = plainError(r.error).text;
  }

  async function fromProfile() {
    error = '';
    const r = await commands.saveBaseResume();
    if (r.status === 'ok') {
      await loadList();
      await pick(r.data);
    } else error = plainError(r.error).text;
  }

  // Typing is kept as you go: a new version is stored a moment after you pause.
  const autosave = new Autosave(async () => {
    if (!open) return null;
    const sent = draft;
    if (sent === open.content) return null;
    const r = await commands.saveDocument(open.id, sent);
    if (r.status !== 'ok') return plainError(r.error).text;
    open = r.data;
    return null;
  });
  $effect(() => {
    if (open && draft !== open.content) untrack(() => autosave.touch());
  });

  function show(d: DocView) {
    open = d;
    draft = d.content;
  }

  async function pick(id: number) {
    error = '';
    message = '';
    const r = await commands.getDocument(id);
    if (r.status === 'ok') {
      show(r.data);
      if (r.data.kind === 'cover_letter') tip('chat-letter');
    }
    else error = plainError(r.error).text;
  }

  async function run(action: 'save' | 'undo' | 'redo') {
    if (!open) return;
    if (action !== 'save') await autosave.flush();
    error = '';
    message = '';
    const r =
      action === 'save'
        ? await commands.saveDocument(open.id, draft)
        : action === 'undo'
          ? await commands.undoDocument(open.id)
          : await commands.redoDocument(open.id);
    if (r.status === 'ok') {
      show(r.data);
      message = action === 'save' ? 'Saved.' : action === 'undo' ? 'Went back one version.' : 'Went forward one version.';
    } else error = plainError(r.error).text;
  }

  async function keepHeld() {
    if (!held) return;
    draft = held.proposed;
    held = null;
    await run('save');
  }

  /** Said in the chat panel: change the open document. Returns what to tell the person. */
  async function chat(text: string): Promise<string> {
    if (!open || !text.trim()) return 'Open a document first.';
    error = '';
    message = '';
    {
      const r = await commands.chatEditDocument(open.id, text.trim(), false);
      if (r.status !== 'ok') {
        error = plainError(r.error).text;
        return plainError(r.error).text;
      }
      show(r.data.doc);
      message = describeEdit(r.data);
      if (r.data.applied) tip('every-version');
      held = r.data.applied ? null : { proposed: r.data.proposed, flagged: r.data.flagged };
      return held ? `${message} I left it as it was; the new text is below if you want to keep it anyway.` : message;
    }
  }

  async function exportAs(kind: 'pdf' | 'docx') {
    if (!open) return;
    error = '';
    message = '';
    savedPath = '';
    const r = await (kind === 'pdf' ? commands.exportDocumentPdf(open.id, a4) : commands.exportDocumentDocx(open.id, a4));
    if (r.status === 'ok') {
      message = `Saved a ${kind === 'pdf' ? 'PDF' : 'Word file'} to ${r.data}`;
      savedPath = r.data;
    } else error = plainError(r.error).text;
  }
</script>

<span class="label">Documents</span>
<p class="lead">Everything CeeVee writes for your job search, with every earlier version. {tabBlurb(tab)}</p>
{#if error}<p role="alert">{error}</p>{/if}
<nav class="seg" aria-label="Document type">
  {#each docTabs as t (t.id)}
    <button class:on={tab === t.id} aria-pressed={tab === t.id} onclick={() => chooseTab(t.id)}>
      {t.label} <span class="count">{shelf(docs, t.id).mine.length + shelf(docs, t.id).perJob.length}</span>
    </button>
  {/each}
</nav>
<div class="actions">
  {#if tab !== 'email'}
    <button onclick={() => { mode = 'write'; open = null; jobDraft = null; }}>{tab === 'cover_letter' ? 'Write a cover letter with AI' : 'Tailor my resume to a job'}</button>
  {/if}
  {#if tab === 'resume'}
    <ImportMenu items={[{ label: 'A resume file', onselect: () => { mode = 'upload'; open = null; } }]} />
  {/if}
  <button class="ghost" onclick={startBlank}>Start from a blank page</button>
</div>
<div class="layout">
  <aside>
    {#if loaded && shelfDocs.mine.length + shelfDocs.perJob.length === 0}
      <p class="note">Nothing here yet.</p>
    {/if}
    {#if shelfDocs.mine.length > 0}
      <span class="label">{tab === 'resume' ? 'Your resume' : 'Yours'}</span>
      <ul>
        {#each shelfDocs.mine as d (d.id)}
          <li><button class="item" class:cur={open?.id === d.id} title={d.title} onclick={() => { mode = 'view'; pick(d.id); }}>{d.title}</button></li>
        {/each}
      </ul>
    {/if}
    {#if shelfDocs.perJob.length > 0}
      <span class="label">Written for a job</span>
      <ul>
        {#each shelfDocs.perJob as d (d.id)}
          <li><button class="item" class:cur={open?.id === d.id} title={d.title} onclick={() => { mode = 'view'; pick(d.id); }}>{jobName(d.title)}</button></li>
        {/each}
      </ul>
    {/if}
  </aside>
  {#if mode === 'upload'}
    <section>
      <h2>Upload a resume</h2>
      <p class="note">Uploading adds a file you already have. To write something new instead, use the other button.</p>
      <ResumeImport showPaste={false} onsaved={async () => { await loadList(); mode = 'view'; }} />
      <div class="row"><button class="ghost" onclick={fromProfile}>Or build one from my profile</button></div>
    </section>
  {:else if mode === 'write'}
    <section>
      <h2>{tab === 'cover_letter' ? 'Write a cover letter' : 'Tailor your resume'}</h2>
      {#if jobDraft && jobDraft.kind === 'tailored_resume' && jobDraft.before !== ''}
        <ResumeReview before={jobDraft.before} after={jobDraft.after} flagged={jobDraft.flagged} bind:content={jobDraft.content} onaccept={keepDraft} onthrow={() => (jobDraft = null)} />
      {:else if jobDraft}
        <p class="note">{draftNote(jobDraft.flagged)}</p>
        <textarea aria-label="Draft {draftLabel(jobDraft.kind)}" rows="16" bind:value={jobDraft.content}></textarea>
        <div class="row">
          <button class="primary" onclick={keepDraft}>Keep it</button>
          <button class="ghost" onclick={() => (jobDraft = null)}>Throw away</button>
        </div>
        <p class="note">After you keep it, you can keep changing it by typing, or by telling CeeVee what to change.</p>
      {:else if jobs.length === 0}
        <p>CeeVee writes these for a specific job. You have no jobs yet, so <a href={resolve('/jobs')}>find or add a job</a> first.</p>
      {:else}
        <label class="field">Which job is it for?
          <select aria-label="Job" bind:value={jobId}>
            <option value={null} disabled>Pick a job</option>
            {#each jobs as j (j.id)}<option value={j.id}>{[j.company, j.title].filter(Boolean).join(', ')}</option>{/each}
          </select>
        </label>
        <label class="field">Tell CeeVee what you want
          <textarea rows="3" bind:value={prompt} oninput={() => (promptEdited = true)}></textarea>
        </label>
        <div class="row">
          <button disabled={writing || jobId === null} title={jobId === null ? 'Choose a job first' : ''} onclick={writeIt}>{writing ? 'Writing…' : 'Write it'}</button>
          <button class="ghost" onclick={() => (mode = 'view')}>Cancel</button>
        </div>
        <p class="note">{tab === 'cover_letter' ? 'A letter is written from your Profile and the job posting.' : 'A tailored copy is made from your resume, the master copy, and the job posting. Your resume itself does not change.'} You see the draft before anything is saved.</p>
      {/if}
    </section>
  {:else if open}
    <section>
      <h2>{open.title}</h2>
      <p class="note">
        {kindLabel(open.kind)}, {open.versions === 1 ? '1 version' : `${open.versions} versions`}.
      </p>
      {#if isResume(open.kind)}
        <div class="row">
          <button class="ghost" onclick={() => (asText = !asText)}>{asText ? 'Use the form' : 'Edit as text'}</button>
        </div>
      {/if}
      {#if isResume(open.kind) && !asText}
        <ResumeForm bind:value={draft} />
      {:else}
        <textarea aria-label="Document text" rows="18" bind:value={draft}></textarea>
      {/if}
      <div class="row">
        <SaveStatus save={autosave} />
        <button class="ghost" onclick={() => run('undo')}>Undo</button>
        <button class="ghost" onclick={() => run('redo')}>Redo</button>
        <button class="ghost" onclick={() => exportAs('pdf')}>Export PDF</button>
        <button class="ghost" onclick={() => exportAs('docx')}>Save as Word</button>
        <label class="paper"><input type="checkbox" bind:checked={a4} /> A4 paper</label>
      </div>
      {#if message}<p role="status">{message}</p>{/if}
      {#if savedPath}<button class="ghost" onclick={() => commands.showInFolder(savedPath)}>Show in folder</button>{/if}
      <FormChatBinding
        form="document"
        values={() => ({})}
        onfill={() => {}}
        handle={chat}
        intro="Tell me what to change in this document, such as: make the opening shorter and warmer. I rewrite it and keep every earlier version."
        placeholder="What should change?"
        chips={['Make it shorter', 'Make the opening warmer']}
        remember={false} />
      <div class="chat">
        {#if held}<p class="note">CeeVee left the text as it was. The new text is below.</p>
        <div class="row"><button class="ghost" onclick={keepHeld}>Keep it anyway</button></div>{/if}
        {#if held}<pre class="held">{held.proposed}</pre>{/if}
      </div>
    </section>
  {:else if loaded}
    <section>
      <h2>{docTabs.find((t) => t.id === tab)?.label}</h2>
      <p>{tabBlurb(tab)}</p>
      <p class="note">Use the buttons above: write one with AI, or {tab === 'resume' ? 'upload a file' : 'start from a blank page'}. Creating and uploading are separate on purpose.</p>
    </section>
  {/if}
</div>

<style>
  .lead { margin: 8px 0 16px; max-width: 70ch; color: var(--body); }
  .seg { align-self: flex-start; margin-bottom: 12px; }
  .count { color: var(--muted); font-size: 12px; margin-left: 4px; }
  .actions { display: flex; gap: 8px; flex-wrap: wrap; align-items: center; }
  .field { display: flex; flex-direction: column; gap: 6px; font-size: 13px; }
  .layout { display: grid; grid-template-columns: 280px 1fr; gap: 24px; margin-top: 24px; }
  @media (max-width: 700px) { .layout { grid-template-columns: 1fr; } }
  aside { display: flex; flex-direction: column; gap: 6px; min-width: 0; padding: 12px; border-radius: 14px; background: var(--raised); box-shadow: var(--sheen), var(--elev-1); align-self: start; }
  section { display: flex; flex-direction: column; gap: 16px; min-width: 0; padding: 16px 20px; border-radius: 14px; background: var(--raised); box-shadow: var(--sheen), var(--elev-1); align-self: start; }
  ul { list-style: none; margin: 0 0 8px; padding: 0; display: flex; flex-direction: column; gap: 2px; }
  .item { display: block; width: 100%; min-height: 30px; padding: 6px 10px; text-align: left; line-height: 1.35; font-weight: 400; background: transparent; box-shadow: none; color: var(--ink); border: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .item:hover:not(:disabled) { background: var(--hover); color: var(--ink); }
  .item.cur { background: var(--raised-2); box-shadow: var(--sheen), var(--elev-1); font-weight: 600; }
  .row { display: flex; gap: 8px; flex-wrap: wrap; }
  textarea { font: 400 14px/1.6 var(--font-body, inherit); background: var(--paper); color: var(--ink); border: 0; box-shadow: var(--sheen), var(--elev-1); padding: 16px; width: 100%; resize: vertical; }
  select { font: inherit; background: var(--paper); color: var(--ink); border: 0; box-shadow: var(--sheen), var(--elev-1); padding: 12px 16px; }
  p { margin: 0; }
  .paper { display: flex; gap: 8px; align-items: center; font-size: 13px; }
  .chat { display: flex; flex-direction: column; gap: 8px; border-top: 1px solid var(--line); padding-top: 16px; }
  .held { white-space: pre-wrap; font: 400 13px/1.5 var(--font-body, inherit); color: var(--body); border: 0; box-shadow: var(--sheen), var(--elev-1); padding: 12px; margin: 0; }
</style>
