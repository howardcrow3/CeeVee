<script lang="ts">
  import { tip } from '$lib/tips.svelte';
  import { plainError } from '$lib/errors';
  import { onMount, untrack } from 'svelte';
  import { commands, type CategoryLine } from '$lib/bindings';
  import { blankForm, describeCategory, edited, formFrom, newCategory, type JobTypeForm } from '$lib/categories';
  import { jobTypeFormFrom, jobTypeValues, type FormUpdate } from '$lib/formchat';
  import Toggle from '$lib/components/Toggle.svelte';
  import EmptyState from '$lib/components/EmptyState.svelte';
  import TbGoLink from '$lib/turtlebox/TbGoLink.svelte';
  import JobTypeSuggestions from '$lib/components/JobTypeSuggestions.svelte';
  import { handoff, takeHandoff } from '$lib/formchat-handoff.svelte';
  import FormChatBinding from '$lib/components/FormChatBinding.svelte';
  import TbSheet from '$lib/turtlebox/TbSheet.svelte';
  import TbIcon from '$lib/turtlebox/TbIcon.svelte';
  import { Autosave } from '$lib/autosave.svelte';

  let items = $state<CategoryLine[]>([]);
  let loaded = $state(false);
  let error = $state('');

  async function load() {
    try {
      const r = await commands.listCategories();
      if (r.status === 'ok') items = r.data;
      else error = plainError(r.error).text;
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
    if (open === 'new') tip('describe-type');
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
      error = plainError(r.error).text;
      return;
    }
    open = null;
    filled = [];
    await load();
    if (items.length >= 2) tip('firm-rules');
  }

  async function saveEdit(): Promise<string | null> {
    const id = open;
    const old = items.find((c) => c.id === id);
    if (typeof id !== 'number' || !old) return null;
    const r = await commands.updateCategory(edited(old, form));
    if (r.status !== 'ok') return plainError(r.error).text;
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
    else error = plainError(r.error).text;
  }

  async function setActive(c: CategoryLine, on: boolean) {
    const r = await commands.setCategoryActive(c.id, on);
    if (r.status === 'ok') await load();
    else error = plainError(r.error).text;
  }
</script>

{#snippet fields()}
  <section class="form" aria-label={open === 'new' ? 'New job type' : 'Job type'}>
    <label class:filled={filled.includes('name')}>Name<input bind:value={form.name} oninput={() => touched('name')} /></label>
    <label class:filled={filled.includes('titles')}>Job titles<input bind:value={form.titles} oninput={() => touched('titles')} /></label>
    <label class:filled={filled.includes('keywords')}>Words the posting should mention<input bind:value={form.keywords} oninput={() => touched('keywords')} /></label>
    <label class:filled={filled.includes('locations')}>Places<input bind:value={form.locations} oninput={() => touched('locations')} /></label>
    <label class:filled={filled.includes('avoid')}>Words to avoid<input bind:value={form.avoid} oninput={() => touched('avoid')} /></label>
    <div class="line" class:filled={filled.includes('remote_ok')}><Toggle bind:checked={form.remote_ok} label="Remote jobs are fine" onchange={() => touched('remote_ok')} /><span>Remote jobs are fine</span></div>
    <div class="line" class:filled={filled.includes('remote_only')}><Toggle bind:checked={form.remote_only} label="Only remote jobs" onchange={() => touched('remote_only')} /><span>Only remote jobs</span></div>
    <label class:filled={filled.includes('min_pay')}>Lowest yearly pay<input placeholder="For example 120k" bind:value={form.min_pay} oninput={() => touched('min_pay')} /></label>
    {#if open === 'new'}
      <div class="row">
        <button class="primary" onclick={save} disabled={form.name.trim() === ''} title={form.name.trim() === '' ? 'Give the job type a name first' : ''}>Create job type</button>
      </div>
    {:else if form.name.trim() === ''}
      <span class="note" role="status">Give the job type a name to save changes.</span>
    {/if}
  </section>
  <FormChatBinding
    form="job_type"
    values={() => jobTypeValues(form)}
    onfill={fromChat}
    intro="Describe the job you want, such as: product manager jobs in Denver or remote, at least 120k. I fill in the form. {open === 'new' ? 'Nothing is created until you choose Create job type.' : 'Changes save themselves.'}"
    placeholder="Describe the job you want"
    chips={['Product manager jobs in Denver or remote, at least 120k']}
    remember={false}
    compact
    start={open === 'new' ? start : ''} />
{/snippet}

<header class="head">
  <span class="label">Job types</span>
  <button class="primary" onclick={startNew}>New job type</button>
</header>
<p class="note lede">Each job type is a saved search. CeeVee sorts new postings into Strong, Possible and Skip against its titles, words and places, and says why. Only remote jobs and lowest pay are hard rules: a job that breaks one is always Skip.</p>

{#if loaded && open !== 'new'}<JobTypeSuggestions onadded={load} />{/if}
{#if error}<p role="alert">{error}</p>{/if}

{#if loaded && !error && items.length === 0}
  <EmptyState title="No job types yet">
    <p>A job type says what you are looking for, such as Product jobs in Denver. <TbGoLink to="New job type" onclick={startNew}>Start a new job type</TbGoLink> and describe it in the chat.</p>
  </EmptyState>
{:else if items.length > 0}
  {#each [{ title: 'Watching', rows: items.filter((c) => c.active) }, { title: 'Paused', rows: items.filter((c) => !c.active) }].filter((g) => g.rows.length) as g (g.title)}
    <section class="group" aria-label={g.title}>
      <header><b>{g.title}</b><span class="note">{g.rows.length === 1 ? '1 job type' : `${g.rows.length} job types`}</span></header>
      <ul class="list" aria-label={`${g.title} job types`}>
        {#each g.rows as c (c.id)}
          <li class:off={!c.active}>
            <span class="med" aria-hidden="true"><TbIcon name="target" weight="duotone" size={22} /></span>
            <button class="hit" onclick={() => startEdit(c)} aria-label={`Edit ${c.name}`}>
              <b>{c.name}</b>
              <span class="note">{describeCategory(c)}</span>
            </button>
            <Toggle checked={c.active} label={`${c.name} is on`} onchange={(v) => setActive(c, v)} />
          </li>
        {/each}
      </ul>
    </section>
  {/each}
{/if}

{#if open === 'new'}
  <TbSheet title={form.name || 'New job type'} sub="Describe it in chat or fill in the form" icon="target" onclose={() => (open = null)} testid="job-type-sheet">
    {@render fields()}
  </TbSheet>
{:else if typeof open === 'number'}
  {@const cur = items.find((c) => c.id === open)}
  <TbSheet title={form.name || cur?.name || 'Job type'} sub="Changes save as you type" icon="target" saveState={autosave.state === 'pending' ? 'saving' : autosave.state} error={autosave.error} onretry={() => autosave.flush()} onclose={closeEdit} testid="job-type-sheet">
    {@render fields()}
    {#snippet footer()}
      {#if cur && removing === cur.id}
        <span class="note">Remove it? Jobs already found stay.</span>
        <span class="row"><button onclick={() => remove(cur)}>Remove</button><button class="ghost" onclick={() => (removing = null)}>Keep</button></span>
      {:else if cur}
        <button class="link danger" onclick={() => (removing = cur.id)}>Remove this job type</button>
      {/if}
    {/snippet}
  </TbSheet>
{/if}

<style>
  .head { display: flex; align-items: center; justify-content: space-between; }
  .lede { max-width: 60ch; margin: 0; }
  .group { background: var(--raised); border-radius: 16px; box-shadow: var(--sheen), var(--elev-1); padding: 6px 20px 14px; }
  .group > header { display: flex; justify-content: space-between; padding: 12px 0 6px; }
  .list { list-style: none; margin: 0; padding: 0; display: grid; gap: 2px; }
  .list li { display: flex; align-items: center; gap: 14px; padding: 10px 12px; border-radius: 12px; transition: transform .15s, box-shadow .15s, background .15s; }
  .list li:hover { background: var(--raised-2); box-shadow: var(--sheen), var(--elev-2); transform: translateY(-1px); }
  .list li.off { opacity: 0.7; }
  .med { flex: none; width: 40px; height: 40px; border-radius: 11px; display: grid; place-items: center; color: #fff; background: linear-gradient(160deg, color-mix(in srgb, var(--accent) 85%, #fff), color-mix(in srgb, var(--accent) 80%, #000)); box-shadow: inset 0 1px 0 rgba(255, 255, 255, .4), 0 4px 10px rgba(0, 0, 0, .16); }
  .hit { all: unset; flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; cursor: pointer; }
  .hit:focus-visible { outline: 2px solid var(--accent); outline-offset: 4px; border-radius: 8px; }
  b { color: var(--ink); font-weight: 550; }
  .form { display: flex; flex-direction: column; gap: 8px; }
  .form label { display: flex; flex-direction: column; gap: 4px; font-size: 12px; color: var(--muted); }
  .line { display: flex; align-items: center; gap: 8px; }
  .row { display: flex; gap: 8px; }
  .filled { border-radius: var(--r-sm, 4px); box-shadow: -3px 0 0 var(--accent); padding-left: 6px; }
  .danger { color: var(--danger); cursor: pointer; }
</style>
