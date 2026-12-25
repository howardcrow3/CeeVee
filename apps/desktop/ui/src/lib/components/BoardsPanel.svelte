<script lang="ts">
  import { resolve } from '$app/paths';
  import { closeSettings } from '$lib/settings-ui.svelte';
  import StarterToggle from './StarterToggle.svelte';
  import JobSites from './JobSites.svelte';
  import ApplyLevel from './ApplyLevel.svelte';
</script>

<section>
  <h2>Where CeeVee looks</h2>
  <p class="note">
    CeeVee reads the job boards of the companies you watch. Add them on the
    <a href={resolve('/companies')} onclick={closeSettings}>Companies page</a>, or tell CeeVee in chat.
  </p>
  <StarterToggle />
  <JobSites />
  <ApplyLevel />
</section>

<style>
  section { display: flex; flex-direction: column; gap: 12px; }
</style>
