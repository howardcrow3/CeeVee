<script lang="ts">
  // Settings, General: whether interview guides come with company news.
  import { onMount } from 'svelte';
  import { commands } from '$lib/bindings';
  import { plainError } from '$lib/errors';
  import Toggle from './Toggle.svelte';

  let on = $state<boolean | null>(null);
  let error = $state('');

  onMount(async () => {
    try {
      const r = await commands.companyNews();
      if (r.status === 'ok') on = r.data;
    } catch {
      // Running outside the desktop app.
    }
  });

  async function set(value: boolean) {
    error = '';
    const r = await commands.setCompanyNews(value);
    if (r.status !== 'ok') {
      on = !value;
      error = plainError(r.error).text;
    }
  }
</script>

{#if on !== null}
  <section>
    <h2>Interview guides</h2>
    <div class="row"><Toggle bind:checked={on} label="Add company news to my interview guides" onchange={set} /><span>Add company news to my interview guides</span></div>
    <p class="note">You see what is new at the company and what to say or ask about it. To find it, CeeVee sends us the company's name and website.</p>
    {#if error}<p role="alert">{error}</p>{/if}
  </section>
{/if}

<style>
  section { display: flex; flex-direction: column; gap: 8px; }
  .row { display: flex; gap: 10px; align-items: center; }
  p { margin: 0; }
</style>
