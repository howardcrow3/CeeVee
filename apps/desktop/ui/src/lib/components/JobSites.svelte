<script lang="ts">
  import { plainError } from '$lib/errors';
  import { onMount } from 'svelte';
  import { commands, type JobSiteLine } from '$lib/bindings';
  import Toggle from './Toggle.svelte';

  let sites = $state<JobSiteLine[]>([]);
  let busy = $state('');
  let error = $state('');

  async function load() {
    try {
      const r = await commands.listJobSites();
      if (r.status === 'ok') sites = r.data;
    } catch {
      /* outside the desktop app */
    }
  }
  onMount(load);

  async function setOn(s: JobSiteLine, on: boolean) {
    error = '';
    const r = await commands.setJobSiteOn(s.source, on);
    if (r.status !== 'ok') error = plainError(r.error).text;
    await load();
  }
  async function signIn(s: JobSiteLine) {
    busy = s.source;
    error = '';
    try {
      const r = await commands.connectJobSite(s.source);
      if (r.status !== 'ok') error = plainError(r.error).text;
    } catch (e) {
      error = `Sign-in stopped unexpectedly: ${String(e)}`;
    } finally {
      busy = '';
      await load();
    }
  }
  async function cancel() {
    await commands.cancelJobSiteSignIn();
  }
  async function signOut(s: JobSiteLine) {
    error = '';
    const r = await commands.disconnectJobSite(s.source);
    if (r.status !== 'ok') error = plainError(r.error).text;
    await load();
  }
</script>

{#if sites.length}
  <div class="sites">
    <h3>Job sites</h3>
    <p class="note">
      CeeVee asks these sites for jobs through their own official connectors or open job feeds, using your job types. A job only
      shows up if it fits a job type. Sites that ask you to sign in open their own page in your browser. CeeVee never sees
      your password. Jobs from Remote OK, We Work Remotely, Himalayas and USAJOBS (the US federal government) are credited to them and link back to their pages.
    </p>
    <ul>
      {#each sites as s (s.source)}
        <li>
          <Toggle checked={s.on} label={`Search ${s.name}`} onchange={(v) => setOn(s, v)} />
          <span class="name">{s.name}</span>
          {#if s.needs_sign_in}
            {#if busy === s.source}
              <span class="note">Waiting for {s.name}. Finish in your browser, or cancel to start over.</span>
              <button class="ghost" onclick={cancel}>Cancel</button>
            {:else if s.signed_in}
              <span class="note">Signed in</span>
              <button class="ghost" onclick={() => signOut(s)} aria-label={`Sign out of ${s.name}`}>Sign out</button>
            {:else}
              <span class="note">Not signed in. {s.name} is searched once you sign in.</span>
              <button onclick={() => signIn(s)} aria-label={`Sign in to ${s.name}`}>Sign in</button>
            {/if}
          {/if}
        </li>
      {/each}
    </ul>
    {#if error}<p role="alert">{error}</p>{/if}
  </div>
{/if}

<style>
  .sites { display: flex; flex-direction: column; gap: 8px; max-width: 60ch; font-size: 13px; }
  h3 { font-size: 13px; margin: 0; }
  ul { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 8px; }
  li { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  .name { font-weight: 600; min-width: 8ch; }
</style>
