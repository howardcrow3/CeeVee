<script lang="ts">
  import { plainError } from '$lib/errors';
  import TbStatTiles, { type StatTile } from '$lib/turtlebox/TbStatTiles.svelte';
  import ImportMenu from '$lib/components/ImportMenu.svelte';
  import TbGoLink from '$lib/turtlebox/TbGoLink.svelte';
  import { onMount } from 'svelte';
  import { commands, type DueLine, type PersonLine } from '$lib/bindings';
  import { importSummary, silenceText, tiers, workLine } from '$lib/people';
  import ProgressPanel from '$lib/components/ProgressPanel.svelte';
  import MeetingsPanel from '$lib/components/MeetingsPanel.svelte';
  import EmptyState from '$lib/components/EmptyState.svelte';

  let people = $state<PersonLine[]>([]);
  let due = $state<DueLine[]>([]);
  let query = $state('');
  let tier = $state('');
  let kind = $state('');
  let result = $state('');
  let error = $state('');
  let busy = $state(false);
  let loaded = $state(false);


  async function load() {
    try {
      const r = await commands.listPeople(query, tier);
      if (r.status === 'ok') {
        people = r.data;
        error = '';
      } else error = plainError(r.error).text;
      const d = await commands.peopleDue();
      if (d.status === 'ok') due = d.data;
    } catch (e) {
      error = `Running outside the desktop app: ${String(e)}`;
    } finally {
      loaded = true;
    }
  }
  onMount(load);

  const shown = $derived(people.filter((p) => (kind === 'recruiter' ? p.recruiter : kind === 'person' ? !p.recruiter : true)));

  const tiles: StatTile[] = $derived([
    { key: 'people', icon: 'users-three', tone: 'accent', value: String(people.length), label: 'People', note: 'You know at these companies' },
    { key: 'due', icon: 'envelope', tone: due.length ? 'warn' : 'ok', value: String(due.length), label: 'To reach out to', note: due.length ? 'Gone quiet' : 'Nobody is waiting', inverse: true }
  ]);

  async function importLinkedin(files: ArrayLike<File>) {
    const file = files[0];
    if (!file) return;
    busy = true;
    result = '';
    try {
      const r = await commands.importLinkedinConnections(await file.text());
      result = r.status === 'ok' ? `Added ${r.data.added} people and updated ${r.data.updated}.` : plainError(r.error).text;
      await load();
    } catch (err) {
      result = `Could not read the file: ${String(err)}`;
    } finally {
      busy = false;
    }
  }

  async function importContacts(files: ArrayLike<File>) {
    const file = files[0];
    if (!file) return;
    busy = true;
    result = '';
    try {
      const r = await commands.importContacts(file.name, await file.text());
      result = r.status === 'ok' ? importSummary(r.data) : plainError(r.error).text;
      await load();
    } catch (err) {
      result = `Could not read the file: ${String(err)}`;
    } finally {
      busy = false;
    }
  }

  async function reachedOut(id: number) {
    const r = await commands.logContact(id, 'message', 'Got in touch');
    if (r.status !== 'ok') error = plainError(r.error).text;
    await load();
  }

  async function notNow(id: number) {
    const r = await commands.snoozePerson(id, 30);
    if (r.status !== 'ok') error = plainError(r.error).text;
    await load();
  }

  async function setTier(id: number, value: string) {
    const r = await commands.setPersonTier(id, value);
    if (r.status !== 'ok') error = plainError(r.error).text;
    await load();
  }
</script>

<span class="label">Network</span>
{#if error}<p role="alert">{error}</p>{/if}
<TbStatTiles {tiles} />
<div class="row">
  <ImportMenu busy={busy} items={[
    { label: 'Contacts file (.vcf or .csv)', accept: '.vcf,.csv,text/vcard,text/csv', id: 'net-contacts', onfiles: importContacts },
    { label: 'LinkedIn Connections.csv', accept: '.csv,text/csv', id: 'net-linkedin', onfiles: importLinkedin }
  ]} />
</div>
{#if result}<p role="status">{result}</p>{/if}

{#if due.length > 0}
  <section class="due">
    <h2>Time to reach out</h2>
    <ul>
      {#each due.slice(0, 5) as d (d.id)}
        <li>
          <div class="who">
            <b>{d.name}</b>
            <span class="muted">{workLine('', d.company)}{d.company ? ' · ' : ''}{silenceText(d.days_silent, d.never_contacted)}</span>
          </div>
          <div class="row">
            <button onclick={() => reachedOut(d.id)}>I reached out</button>
            <button class="ghost" onclick={() => notNow(d.id)}>Not now</button>
          </div>
        </li>
      {/each}
    </ul>
    {#if due.length > 5}<p class="muted">And {due.length - 5} more.</p>{/if}
  </section>
{/if}

<ProgressPanel refresh={due.length} />

<MeetingsPanel {people} />

{#if people.length === 0 && !query && !tier && loaded && !error}
  <EmptyState title="Who you know">
    <p><TbGoLink to="Import contacts" onclick={() => document.getElementById('net-contacts')?.click()}>Import a contacts file</TbGoLink> (.vcf or .csv from Google, Outlook or your phone) or <TbGoLink to="Import LinkedIn" onclick={() => document.getElementById('net-linkedin')?.click()}>your LinkedIn Connections.csv</TbGoLink>. CeeVee reads it on this computer and shows the people you know next to each job.</p>
  </EmptyState>
{:else}
  <div class="row filters">
    <input type="search" placeholder="Search people" aria-label="Search people" bind:value={query} oninput={load} />
    <select aria-label="Closeness" bind:value={tier} onchange={load}>
      <option value="">Everyone</option>
      {#each tiers as t (t.value)}<option value={t.value}>{t.label}</option>{/each}
    </select>
    <select aria-label="Kind of contact" bind:value={kind}>
      <option value="">People and recruiters</option>
      <option value="recruiter">Headhunters and recruiters</option>
      <option value="person">People you know</option>
    </select>
  </div>
  <ul>
    {#each shown as p (p.id)}
      <li>
        <div class="who">
          <b>{p.name}{#if p.recruiter} <span class="badge">Recruiter</span>{/if}</b>
          <span class="muted">{workLine(p.title, p.company)}</span>
        </div>
        <select aria-label="Closeness of {p.name}" value={p.tier} onchange={(e) => setTier(p.id, e.currentTarget.value)}>
          {#each tiers as t (t.value)}<option value={t.value}>{t.label}</option>{/each}
        </select>
      </li>
    {:else}
      <li>No one matches.</li>
    {/each}
  </ul>
{/if}

<style>
  .row { display: flex; gap: 8px; margin-top: 16px; align-items: center; }
  .filters input { flex: 1; max-width: 360px; }
  ul { list-style: none; padding: 6px; margin: 16px 0 0; max-width: 760px; border: 0; border-radius: 14px; box-shadow: var(--sheen), var(--elev-1); background: var(--raised); }
  li { display: flex; justify-content: space-between; align-items: center; gap: 12px; padding: 8px 10px; border-radius: 10px; }
  li:hover { background: var(--hover); }
  .who { display: flex; flex-direction: column; min-width: 0; }
  b { color: var(--ink); font-weight: 500; }
  .badge { font-size: 11px; font-weight: 500; padding: 1px 7px; border-radius: 999px; background: var(--hover); color: var(--ink-muted, inherit); }
  .muted { color: var(--ink-muted, inherit); opacity: 0.8; }
  .due { margin-top: 24px; max-width: 760px; padding: 14px 16px; border-radius: 14px; background: var(--raised); box-shadow: var(--sheen), var(--elev-1); }
  .due h2 { margin: 0; }
  input, select { font: inherit; background: var(--paper); color: var(--ink); border: 0; box-shadow: var(--sheen), var(--elev-1); padding: 6px 10px; }
</style>
