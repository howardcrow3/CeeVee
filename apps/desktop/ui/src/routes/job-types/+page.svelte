<script lang="ts">
  import { onMount } from 'svelte';
  import { commands, type CategoryLine } from '$lib/bindings';
  import { blankForm, describeCategory, edited, formFrom, newCategory, type JobTypeForm } from '$lib/categories';
  import { jobTypeFormFrom, jobTypeValues, type FormUpdate } from '$lib/formchat';
  import Toggle from '$lib/components/Toggle.svelte';
  import EmptyState from '$lib/components/EmptyState.svelte';
  import { handoff, takeHandoff } from '$lib/formchat-handoff.svelte';
  import { takeOpen } from '$lib/first-steps-open.svelte';
  import FormChat from '$lib/components/FormChat.svelte';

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
  onMount(() => {
    // The home page's "Add job type" step lands straight on a new, empty form.
    if (takeOpen('new_job_type') && open === null) startNew();
    load();
  });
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

  async function save() {
    error = '';
    const current = open;
    const r =
      current === 'new'
        ? await commands.createCategory(newCategory(form))
        : await commands.updateCategory(edited(items.find((c) => c.id === current)!, form));
    if (r.status !== 'ok') {
      error = r.error;
      return;
    }
    open = null;
    filled = [];
    await load();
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
        <button onclick={save} disabled={form.name.trim() === ''}>{saveLabel}</button>
        <button class="ghost" onclick={() => (open = null)}>Cancel</button>
      </div>
    </section>
    <FormChat
      form="job_type"
      values={() => jobTypeValues(form)}
      onfill={fromChat}
      intro="Describe the job you want, such as: product manager jobs in Denver or remote, at least 120k. I fill in the form. Nothing is saved until you choose {saveLabel}."
      placeholder="Describe the job you want"
      start={open === 'new' ? start : ''} />
  </div>
{/snippet}

<header class="head">
  <span class="label">Job types</span>
  <button onclick={startNew}>{open === 'new' ? 'Cancel' : 'New job type'}</button>
</header>
<p class="note lede">Each job type is a saved search. CeeVee sorts new postings into Strong, Possible and Skip against its titles, words and places, and says why. Only remote jobs and lowest pay are hard rules: a job that breaks one is always Skip. Describe a job type in the chat, or fill in the form yourself. Separate several entries with commas.</p>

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
  .list { list-style: none; margin: 0; padding: 0; border: 1px solid var(--line); border-radius: var(--r-md); background: var(--surface); }
  .list li { display: flex; align-items: center; justify-content: space-between; gap: 16px; padding: 8px 12px; border-bottom: 1px solid var(--line); }
  .list li:last-child { border-bottom: 0; }
  .list li.off .text { opacity: 0.6; }
  .list li.edit { display: block; }
  .acts { display: flex; align-items: center; gap: 8px; flex-shrink: 0; }
  .text { display: flex; flex-direction: column; gap: 2px; min-width: 0; }
  b { color: var(--ink); font-weight: 500; }
  .pair { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); gap: 16px; align-items: start; }
  @media (max-width: 900px) { .pair { grid-template-columns: minmax(0, 1fr); } }
  .form { display: flex; flex-direction: column; gap: 8px; max-width: 520px; padding: 12px; border: 1px solid var(--line); border-radius: var(--r-md); background: var(--surface); }
  .form label { display: flex; flex-direction: column; gap: 4px; font-size: 12px; color: var(--muted); }
  .line { display: flex; align-items: center; gap: 8px; }
  .row { display: flex; gap: 8px; }
  .filled { border-radius: var(--r-sm, 4px); box-shadow: -3px 0 0 var(--accent); padding-left: 6px; }
</style>
