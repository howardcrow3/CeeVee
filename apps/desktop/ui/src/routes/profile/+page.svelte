<script lang="ts">
  import { plainError } from '$lib/errors';
  import { onDestroy, onMount, untrack } from 'svelte';
  import { resolve } from '$app/paths';
  import { commands, type AnswerView, type ProfileEntryView, type ProfileUse, type ProfileView } from '$lib/bindings';
  import { answersFrom, answerValues, blankEntry, blankProfile, chatEntryValues, entryForm, entryFrom, joinNames, profileFrom, profileGaps, profileOpening, profileValues, sectionInfo, splitNames, usedBy, type EntryKind, type SectionId } from '$lib/profile';
  import type { FormUpdate } from '$lib/formchat';
  import { handoff, takeHandoff } from '$lib/formchat-handoff.svelte';
  import FormChatBinding from '$lib/components/FormChatBinding.svelte';
  import ResumeImport from '$lib/components/ResumeImport.svelte';
  import MonthPicker from '$lib/components/MonthPicker.svelte';
  import SaveStatus from '$lib/components/SaveStatus.svelte';
  import { Autosave } from '$lib/autosave.svelte';

  let p = $state<ProfileView>(blankProfile());
  let saved = $state('');
  let usage = $state<ProfileUse[]>([]);
  let loaded = $state(false);
  let error = $state('');
  let message = $state('');
  let filled = $state<string[]>([]);
  let start = $state('');
  let showImport = $state(true);
  // The text boxes for lists, kept as text while typing.
  let skillsText = $state('');
  let linksText = $state('');
  const current = (): ProfileView => ({ ...p, skills: splitNames(skillsText), links: splitNames(linksText.replace(/\n/g, ',')) });

  // The common application questions: saved on their own, and kept on this computer.
  let answers = $state<AnswerView[]>([]);
  let savedAnswers = $state('[]');
  const answerKey = $derived(JSON.stringify(answers.map((a) => [a.id, a.value])));
  const answerSave = new Autosave(saveAnswers);

  const autosave = new Autosave(save);
  const snapshot = $derived(JSON.stringify(current()));
  const dirty = $derived(loaded && snapshot !== saved);
  const use = (s: SectionId) => usedBy(usage.find((u) => u.section === s));

  function show(v: ProfileView) {
    p = v;
    skillsText = joinNames(v.skills);
    linksText = v.links.join('\n');
    saved = JSON.stringify(current());
  }

  async function load() {
    try {
      const r = await commands.getProfileView();
      if (r.status === 'ok') {
        show(r.data);
      } else error = plainError(r.error).text;
      const u = await commands.profileUsage();
      if (u.status === 'ok') usage = u.data;
      const a = await commands.getProfileAnswers();
      if (a.status === 'ok') {
        answers = a.data;
        savedAnswers = JSON.stringify(a.data.map((x) => [x.id, x.value]));
      }
    } catch (e) {
      error = `Running outside the desktop app: ${String(e)}`;
    } finally {
      loaded = true;
    }
  }
  onMount(load);

  /** Said in the main chat before coming here: it is filled in on this page. */
  $effect(() => {
    if (handoff.form !== 'profile') return;
    const m = takeHandoff('profile');
    if (m !== '') start = m;
  });

  /** A job or school being filled in by chat before it goes on the list: a new one, or one being changed. */
  let draft = $state<{ kind: EntryKind; index: number | null; entry: ProfileEntryView; start: string } | null>(null);

  $effect(() => {
    for (const [kind, form] of [['job', 'profile_job'], ['school', 'profile_school']] as const) {
      if (handoff.form !== form) continue;
      const m = takeHandoff(form);
      if (m !== '') draft = { kind, index: null, entry: blankEntry(), start: m };
    }
  });

  function openDraft(kind: EntryKind, index: number | null) {
    const list = kind === 'job' ? p.experience : p.education;
    draft = { kind, index, entry: index === null ? blankEntry() : { ...list[index], bullets: [...list[index].bullets] }, start: '' };
  }

  function keepDraft() {
    if (!draft) return;
    const list = draft.kind === 'job' ? p.experience : p.education;
    if (draft.index === null) list.unshift(draft.entry);
    else list[draft.index] = draft.entry;
    draft = null;
    message = '';
  }


  async function saveAnswers(): Promise<string | null> {
    const sent = answers.map((a) => ({ id: a.id, value: a.value }));
    const r = await commands.saveProfileAnswers(sent);
    if (r.status !== 'ok') return plainError(r.error).text;
    savedAnswers = JSON.stringify(sent.map((a) => [a.id, a.value]));
    return null;
  }

  $effect(() => {
    if (loaded && answerKey !== savedAnswers) untrack(() => answerSave.touch());
  });

  function fromChat(u: FormUpdate) {
    p = profileFrom(u.values, p);
    answers = answersFrom(u.values, answers);
    skillsText = joinNames(p.skills);
    linksText = p.links.join('\n');
    filled = u.changed;
    message = '';
  }

  function touched(key: string) {
    filled = filled.filter((k) => k !== key);
  }

  /** Saves what is on the page now. Inputs are left alone, so typing is never interrupted. */
  async function save(): Promise<string | null> {
    const sent = current();
    const r = await commands.saveProfileView(sent);
    if (r.status !== 'ok') return plainError(r.error).text;
    saved = JSON.stringify(sent);
    filled = [];
    const u = await commands.profileUsage();
    if (u.status === 'ok') usage = u.data;
    return null;
  }

  // Any change after the first load is saved a moment after the person pauses.
  $effect(() => {
    if (loaded && snapshot !== saved) untrack(() => autosave.touch());
  });
  onDestroy(() => {
    if (answerKey !== savedAnswers) void answerSave.flush();
    if (dirty) void autosave.flush();
  });

  async function rebuild() {
    error = message = '';
    await autosave.flush();
    const r = await commands.saveBaseResume();
    if (r.status === 'ok') {
      message = 'Your base resume in Documents now matches this profile.';
      const u = await commands.profileUsage();
      if (u.status === 'ok') usage = u.data;
    } else error = plainError(r.error).text;
  }

  function addEntry(list: ProfileEntryView[]) {
    list.push(blankEntry());
  }
  function removeEntry(list: ProfileEntryView[], i: number) {
    list.splice(i, 1);
  }
</script>

{#snippet head(id: SectionId)}
  <header class="sec">
    <h2>{sectionInfo[id].title}</h2>
    <p class="note">{sectionInfo[id].blurb} <span class="used">{use(id)}</span></p>
  </header>
{/snippet}

{#snippet entries(list: ProfileEntryView[], kind: 'job' | 'school')}
  {#if draft && draft.kind === kind}
    <div class="entry draft" aria-label="{kind === 'job' ? 'Job' : 'School'} being filled in">
      <div class="pair">
        <div class="form">
          <div class="two">
            <label>{kind === 'job' ? 'Job title' : 'Degree'}<input bind:value={draft.entry.title} /></label>
            <label>{kind === 'job' ? 'Company' : 'School'}<input bind:value={draft.entry.organization} /></label>
          </div>
          <div class="two">
            <label>Started<MonthPicker label="Started" bind:value={draft.entry.start_date} /></label>
            <label>Ended <span class="hint">(blank if current)</span><MonthPicker label="Ended" bind:value={draft.entry.end_date} /></label>
          </div>
          {#if kind === 'job'}
            <label>Place<input bind:value={draft.entry.location} /></label>
            <label>What you did <span class="hint">(one line each)</span>
              <textarea rows="3" value={draft.entry.bullets.join('\n')} oninput={(ev) => draft && (draft.entry.bullets = ev.currentTarget.value.split('\n'))}></textarea>
            </label>
          {/if}
          <div class="row">
            <button onclick={keepDraft} disabled={draft.entry.title.trim() === ''} title={draft.entry.title.trim() === '' ? 'Add a title first' : ''}>{draft.index === null ? 'Add to the list' : 'Keep the change'}</button>
            <button class="ghost" onclick={() => (draft = null)}>Cancel</button>
          </div>
        </div>
        <FormChatBinding
          form={entryForm[kind]}
          values={() => chatEntryValues(kind, draft!.entry)}
          onfill={(u) => draft && (draft.entry = entryFrom(u.values, draft.entry))}
          intro={kind === 'job' ? 'Tell me about the job, such as: I was a senior analyst at Northfield from March 2021 to June 2024, and I built the weekly dashboards.' : 'Tell me about the school, such as: B.S. in industrial engineering from Ohio State, 2018.'}
          placeholder="Describe it"
          start={draft.start}
          remember={false}
          compact />
      </div>
    </div>
  {/if}
  {#each list as e, i (i)}
    <div class="entry">
      <div class="two">
        <label>{kind === 'job' ? 'Job title' : 'Degree'}<input bind:value={e.title} /></label>
        <label>{kind === 'job' ? 'Company' : 'School'}<input bind:value={e.organization} /></label>
      </div>
      <div class="two">
        <label>Started<MonthPicker label="Started" bind:value={e.start_date} /></label>
        <label>Ended <span class="hint">(blank if current)</span><MonthPicker label="Ended" bind:value={e.end_date} /></label>
      </div>
      {#if kind === 'job'}
        <label>Place<input bind:value={e.location} /></label>
        <label>What you did <span class="hint">(one line each)</span>
          <textarea rows="3" value={e.bullets.join('\n')} oninput={(ev) => (e.bullets = ev.currentTarget.value.split('\n'))}></textarea>
        </label>
      {/if}
      <div class="row">
        <button class="ghost" onclick={() => openDraft(kind, i)}>Change it by chatting</button>
        <button class="ghost" onclick={() => removeEntry(list, i)}>Remove this {kind === 'job' ? 'job' : 'school'}</button>
      </div>
    </div>
  {/each}
  <div class="row">
    <button class="ghost" onclick={() => openDraft(kind, null)}>{kind === 'job' ? 'Add a job by chatting' : 'Add a school by chatting'}</button>
    <button class="ghost" onclick={() => addEntry(list)}>{kind === 'job' ? 'Add a job by hand' : 'Add a school by hand'}</button>
  </div>
{/snippet}

<header class="top">
  <span class="label">Profile</span>
  <div class="row">
    <SaveStatus save={autosave} />
    {#if loaded && p.full_name.trim() !== ''}<button class="link" onclick={rebuild} title="Rewrite your resume in Documents from this profile. The version it replaces is one Undo away.">Rebuild my base resume now</button>{/if}
  </div>
</header>
<p class="note lede">This is the one place your details live. New cover letters use it right away. Your resume in Documents is its own copy: after a change here, press Rebuild my base resume now to bring it up to date. Copies already made for a job stay as they are. Fill it in below, tell the chat, or start from a resume you already have.</p>
{#if error}<p role="alert">{error}</p>{/if}
{#if message}<p role="status">{message}</p>{/if}

{#if loaded}
  <details class="import" bind:open={showImport}>
    <summary>Fill it in from a resume</summary>
    <ResumeImport onsaved={load} />
  </details>
{/if}

<div class="pair">
  <div class="form">
    <section aria-label="Contact">
      {@render head('contact')}
      <div class="two">
        <label class:filled={filled.includes('full_name')}>Name<input bind:value={p.full_name} oninput={() => touched('full_name')} /></label>
        <label class:filled={filled.includes('email')}>Email<input type="email" bind:value={p.email} oninput={() => touched('email')} /></label>
      </div>
      <div class="two">
        <label class:filled={filled.includes('phone')}>Phone<input bind:value={p.phone} oninput={() => touched('phone')} /></label>
        <label class:filled={filled.includes('location')}>Place<input placeholder="Dayton, OH" bind:value={p.location} oninput={() => touched('location')} /></label>
      </div>
    </section>
    <section aria-label="Headline">
      {@render head('headline')}
      <label class:filled={filled.includes('headline')}>Headline<input placeholder="Senior data analyst" bind:value={p.headline} oninput={() => touched('headline')} /></label>
    </section>
    <section aria-label="Summary">
      {@render head('summary')}
      <label class:filled={filled.includes('summary')}>Summary<textarea rows="4" bind:value={p.summary} oninput={() => touched('summary')}></textarea></label>
    </section>
    <section aria-label="Work history">
      {@render head('experience')}
      {@render entries(p.experience, 'job')}
    </section>
    <section aria-label="Education">
      {@render head('education')}
      {@render entries(p.education, 'school')}
    </section>
    <section aria-label="Skills">
      {@render head('skills')}
      <label class:filled={filled.includes('skills')}>Skills <span class="hint">(separate with commas)</span><input bind:value={skillsText} oninput={() => touched('skills')} /></label>
    </section>
    <section aria-label="Links">
      {@render head('links')}
      <label class:filled={filled.includes('links')}>Links <span class="hint">(one on each line)</span><textarea rows="3" bind:value={linksText} oninput={() => touched('links')}></textarea></label>
    </section>
    <section aria-label="Common application questions">
      <header class="sec">
        <h2>Common application questions</h2>
        <p class="note">Work authorization, visa, military, the voluntary equal-opportunity questions, and everyday ones such as relocating, that most applications ask. Every one is optional. CeeVee only uses what you pick here and never guesses: a question you leave blank is left for you. These stay on this computer and are never put in a resume or shared with other apps. <SaveStatus save={answerSave} /></p>
      </header>
      <div class="two">
        {#each answers as a (a.id)}
          <label>{a.label}
            <select aria-label={a.label} bind:value={a.value}>
              <option value="">Not answered</option>
              {#each a.options as o (o)}<option value={o}>{o}</option>{/each}
            </select>
          </label>
        {/each}
      </div>
    </section>
    <p class="note">Job preferences, such as roles, places and pay, live on <a href={resolve('/job-types')}>Job types</a>, one set for each kind of job you want.</p>
  </div>
  <FormChatBinding
      form="profile"
      values={() => ({ ...profileValues({ ...p, skills: splitNames(skillsText), links: splitNames(linksText.replace(/\n/g, ',')) }), ...answerValues(answers) })}
      onfill={fromChat}
      opening={() => profileOpening(p)}
      followUp={() => profileGaps(current())}
      chips={['My phone is 614-555-0100', 'I know SQL and Python', 'I am a senior data analyst in Dayton']}
      placeholder="Type your answer, or tell me what to change"
      {start} />
</div>

<style>
  .top { display: flex; align-items: center; justify-content: space-between; gap: 12px; }
  .lede { max-width: 64ch; margin: 4px 0 12px; }
  .row { display: flex; gap: 8px; align-items: center; flex-wrap: wrap; }
  .pair { display: grid; grid-template-columns: minmax(0, 1fr); gap: 16px; align-items: start; max-width: 860px; }
  @media (max-width: 900px) { .pair { grid-template-columns: minmax(0, 1fr); } }
  .pair .pair { grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); }
  .form { display: flex; flex-direction: column; gap: 12px; }
  .form section { display: flex; flex-direction: column; gap: 8px; padding: 12px; border: 0; box-shadow: var(--sheen), var(--elev-1); border-radius: 14px; background: var(--surface); }
  .sec h2 { margin: 0; font-size: 14px; font-weight: 600; }
  .sec p { margin: 2px 0 0; }
  .used { color: var(--muted); }
  label { display: flex; flex-direction: column; gap: 4px; font-size: 12px; color: var(--muted); }
  .hint { font-weight: 400; }
  .two { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); gap: 8px; }
  .entry { display: flex; flex-direction: column; gap: 8px; padding: 8px 0; border-top: 1px solid var(--line); }
  textarea { font: inherit; background: var(--paper); color: var(--ink); border: 0; box-shadow: var(--sheen), var(--elev-1); padding: 8px; resize: vertical; }
  .import { margin: 0 0 12px; padding: 8px 12px; border: 0; box-shadow: var(--sheen), var(--elev-1); border-radius: 14px; background: var(--surface); }
  .import summary { cursor: pointer; }
  .import :global(.import) { margin-top: 8px; }
  .filled { border-radius: var(--r-sm, 4px); box-shadow: -3px 0 0 var(--accent); padding-left: 6px; }
</style>
