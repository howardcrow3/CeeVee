<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { commands, type CategoryLine } from '$lib/bindings';
  import { blankForm, describeCategory, edited, formFrom, newCategory, type JobTypeForm } from '$lib/categories';
  import { jobTypeFormFrom, jobTypeValues, type FormUpdate } from '$lib/formchat';
  import Toggle from '$lib/components/Toggle.svelte';
  import EmptyState from '$lib/components/EmptyState.svelte';
  import JobTypeSuggestions from '$lib/components/JobTypeSuggestions.svelte';
  import { handoff, takeHandoff } from '$lib/formchat-handoff.svelte';
  import FormChat from '$lib/components/FormChat.svelte';
  import SaveStatus from '$lib/components/SaveStatus.svelte';
  import { Autosave } from '$lib/autosave.svelte';

  let items = $state<CategoryLine[]>([]);
  let loaded = $state(false);
  let error = $state('');

  async function load() {
    try {
      const r = await commands.listCategories();
      if (r.status === 'ok') items = r.data;
      else error = r.error;
    } catch (e) {
      error = `Running outside the desktop app: ${String(e)}`;
    } finally {
      loaded = true;
    }
  }
  /** Said in the main chat before coming here: opens a new form and fills it from that message. */
  let start = $state('');
  onMount(load);
  $effect(() => {
    if (handoff.form !== 'job_type') return;
    const m = takeHandoff('job_type');
    if (m !== '') {
      start = m;
      open = 'new';
    }
  });

  /** The one form on the page: a new job type (`'new'`) or the one being edited (its id). */
  let open = $state<'new' | number | null>(null);
  let form = $state<JobTypeForm>(blankForm());
  /** Fields the chat just filled in, shown marked until the person changes them. */
  let filled = $state<string[]>([]);
  let removing = $state<number | null>(null);

  function startNew() {
    start = '';
    open = open === 'new' ? null : 'new';
    form = blankForm();
    filled = [];
  }

  function startEdit(c: CategoryLine) {
    start = '';
    open = c.id;
    removing = null;
    form = formFrom(c);
    savedForm = JSON.stringify(form);
    autosave.reset();
    filled = [];
  }

  function fromChat(u: FormUpdate) {
    form = jobTypeFormFrom(u.values, form);
    filled = u.changed;
  }

  /** The person touched a field: it is theirs now, so it is no longer marked as filled by chat. */
  function touched(key: string) {
    filled = filled.filter((k) => k !== key);
  }

  /** A new job type is created with the button. One that already exists saves itself as it is edited. */
  async function save() {
    error = '';
    const r = await commands.createCategory(newCategory(form));
    if (r.status !== 'ok') {
      error = r.error;
      return;
    }
    open = null;
    filled = [];
    await load();
  }

  async function saveEdit(): Promise<string | null> {
    const id = open;
    const old = items.find((c) => c.id === id);
    if (typeof id !== 'number' || !old) return null;
    const r = await commands.updateCategory(edited(old, form));
    if (r.status !== 'ok') return r.error;
    items = items.map((c) => (c.id === id ? r.data : c));
    savedForm = JSON.stringify(form);
    filled = [];
    return null;
  }

  const autosave = new Autosave(saveEdit);
  let savedForm = $state('');
  $effect(() => {
    const snap = JSON.stringify(form);
    if (typeof open === 'number' && snap !== savedForm && form.name.trim() !== '') untrack(() => autosave.touch());
  });

  async function closeEdit() {
    await autosave.flush();
    autosave.reset();
    open = null;
  }

  async function remove(c: CategoryLine) {
    error = '';
    const r = await commands.deleteCategory(c.id);
    removing = null;
    if (r.status === 'ok') await load();
    else error = r.error;
  }

  async function setActive(c: CategoryLine, on: boolean) {
    const r = await commands.setCategoryActive(c.id, on);
    if (r.status === 'ok') await load();
    else error = r.error;
  }
</script>

{#snippet editor(title: string, saveLabel: string)}
  <div class="pair">
    <section class="form" aria-label={title}>
      <label class:filled={filled.includes('name')}>Name<input bind:value={form.name} oninput={() => touched('name')} /></label>
      <label class:filled={filled.includes('titles')}>Job titles<input bind:value={form.titles} oninput={() => touched('titles')} /></label>
      <label class:filled={filled.includes('keywords')}>Words the posting should mention<input bind:value={form.keywords} oninput={() => touched('keywords')} /></label>
      <label class:filled={filled.includes('locations')}>Places<input bind:value={form.locations} oninput={() => touched('locations')} /></label>
      <label class:filled={filled.includes('avoid')}>Words to avoid<input bind:value={form.avoid} oninput={() => touched('avoid')} /></label>
      <div class="line" class:filled={filled.includes('remote_ok')}><Toggle bind:checked={form.remote_ok} label="Remote jobs are fine" onchange={() => touched('remote_ok')} /><span>Remote jobs are fine</span></div>
      <div class="line" class:filled={filled.includes('remote_only')}><Toggle bind:checked={form.remote_only} label="Only remote jobs" onchange={() => touched('remote_only')} /><span>Only remote jobs</span></div>
      <label class:filled={filled.includes('min_pay')}>Lowest yearly pay<input placeholder="For example 120k" bind:value={form.min_pay} oninput={() => touched('min_pay')} /></label>
      <div class="row">
        {#if open === 'new'}
          <button onclick={save} disabled={form.name.trim() === ''} title={form.name.trim() === '' ? 'Give the job type a name first' : ''}>{saveLabel}</button>
          <button class="ghost" onclick={() => (open = null)}>Cancel</button>
        {:else}
          <button onclick={closeEdit} title="Your changes are already saved">Done</button>
          <SaveStatus save={autosave} />
          {#if form.name.trim() === ''}<span class="note" role="status">Give the job type a name to save changes.</span>{/if}
        {/if}
      </div>
    </section>
    <FormChat
      form="job_type"
      values={() => jobTypeValues(form)}
      onfill={fromChat}
      intro="Describe the job you want, such as: product manager jobs in Denver or remote, at least 120k. I fill in the form. {open === 'new' ? `Nothing is saved until you choose ${saveLabel}.` : 'Changes save themselves.'}"
      placeholder="Describe the job you want"
      chips={['Product manager jobs in Denver or remote, at least 120k']}
      remember={false}
      start={open === 'new' ? start : ''} />
  </div>
{/snippet}

<header class="head">
  <span class="label">Job types</span>
  <button class="primary" onclick={startNew}>{open === 'new' ? 'Cancel' : 'New job type'}</button>
</header>
<p class="note lede">Each job type is a saved search. CeeVee sorts new postings into Strong, Possible and Skip against its titles, words and places, and says why. Only remote jobs and lowest pay are hard rules: a job that breaks one is always Skip. Describe a job type in the chat, or fill in the form yourself. Separate several entries with commas.</p>

{#if loaded && open !== 'new'}<JobTypeSuggestions onadded={load} />{/if}
{#if open === 'new'}{@render editor('New job type', 'Create')}{/if}
{#if error}<p role="alert">{error}</p>{/if}

{#if loaded && !error && items.length === 0 && open !== 'new'}
  <EmptyState title="No job types yet">
    <p>A job type says what you are looking for, such as Product jobs in Denver. Choose New job type and describe it in the chat.</p>
  </EmptyState>
{:else if items.length > 0}
  <ul class="list" aria-label="Job types">
    {#each items as c (c.id)}
      <li class:off={!c.active && open !== c.id} class:edit={open === c.id}>
        {#if open === c.id}
          {@render editor(`Edit ${c.name}`, 'Save')}
        {:else}
          <div class="text">
            <b>{c.name}</b>
            <span class="note">{describeCategory(c)}</span>
          </div>
          <div class="acts">
            {#if removing === c.id}
              <span class="note">Remove it? Jobs already found stay.</span>
              <button onclick={() => remove(c)}>Remove</button>
              <button class="ghost" onclick={() => (removing = null)}>Keep</button>
            {:else}
              <button class="ghost" onclick={() => startEdit(c)}>Edit</button>
              <button class="ghost" onclick={() => (removing = c.id)}>Remove</button>
            {/if}
            <Toggle checked={c.active} label={`${c.name} is on`} onchange={(v) => setActive(c, v)} />
          </div>
        {/if}
      </li>
    {/each}
  </ul>
{/if}

<style>
  .head { display: flex; align-items: center; justify-content: space-between; }
  .lede { max-width: 60ch; margin: 0; }
  .list { list-style: none; margin: 0; padding: 0; border: 0; box-shadow: var(--sheen), var(--elev-1); border-radius: 14px; background: var(--surface); }
  .list li { display: flex; align-items: center; justify-content: space-between; gap: 16px; padding: 8px 12px; border-bottom: 1px solid var(--line); }
  .list li:last-child { border-bottom: 0; }
  .list li.off .text { opacity: 0.6; }
  .list li.edit { display: block; }
  .acts { display: flex; align-items: center; gap: 8px; flex-shrink: 0; }
  .text { display: flex; flex-direction: column; gap: 2px; min-width: 0; }
  b { color: var(--ink); font-weight: 500; }
  .pair { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); gap: 16px; align-items: start; }
  @media (max-width: 900px) { .pair { grid-template-columns: minmax(0, 1fr); } }
  .form { display: flex; flex-direction: column; gap: 8px; max-width: 520px; padding: 12px; border: 0; box-shadow: var(--sheen), var(--elev-1); border-radius: 14px; background: var(--surface); }
  .form label { display: flex; flex-direction: column; gap: 4px; font-size: 12px; color: var(--muted); }
  .line { display: flex; align-items: center; gap: 8px; }
  .row { display: flex; gap: 8px; }
  .filled { border-radius: var(--r-sm, 4px); box-shadow: -3px 0 0 var(--accent); padding-left: 6px; }
</style>
