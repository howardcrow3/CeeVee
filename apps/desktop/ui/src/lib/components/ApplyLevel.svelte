<script lang="ts">
  import { plainError } from '$lib/errors';
  import { onMount } from 'svelte';
  import { commands } from '$lib/bindings';
  import Toggle from './Toggle.svelte';

  let on = $state(false);
  let error = $state('');

  onMount(async () => {
    try {
      const r = await commands.getAutoApply();
      if (r.status === 'ok') on = r.data;
    } catch {
      /* outside the desktop app */
    }
  });

  async function change(v: boolean) {
    error = '';
    const r = await commands.setAutoApply(v);
    if (r.status !== 'ok') {
      error = plainError(r.error).text;
      on = !v;
    }
  }
</script>

<div class="apply">
  <h3>Applying</h3>
  <div class="line">
    <Toggle checked={on} label="Apply automatically" onchange={change} />
    <span>
      Fill in and submit applications without asking each time, including on Indeed and ZipRecruiter. You sign in to job sites
      yourself in the window CeeVee opens; it never types a password. CeeVee still stops and leaves the window open when an
      answer is missing, when an answer such as pay or work authorization deserves a look, or when a sign-in page or CAPTCHA is
      in the way. Off, CeeVee fills the form in and asks before it submits. Those sites' rules limit automated use, so your
      account there could be restricted.
    </span>
  </div>
  {#if error}<p role="alert">{error}</p>{/if}
</div>

<style>
  .apply { display: flex; flex-direction: column; gap: 8px; max-width: 60ch; font-size: 13px; }
  h3 { font-size: 13px; margin: 0; }
  .line { display: flex; align-items: flex-start; gap: 8px; }
  .line :global(.toggle) { margin-top: 2px; }
</style>
