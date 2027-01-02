<script lang="ts">
  // Settings, General: the switch for tips.
  import { setTips, tipUi } from '$lib/tips.svelte';
  import Toggle from './Toggle.svelte';
</script>

<section>
  <h2>Tips</h2>
  <div class="row"><Toggle checked={tipUi.memory.on} label="Show tips while I work" onchange={setTips} /><span>Show tips while I work</span></div>
  <p class="note">At most one a day, and each only once. All of them are under Help.</p>
</section>

<style>
  section { display: flex; flex-direction: column; gap: 8px; }
  .row { display: flex; gap: 10px; align-items: center; }
  p { margin: 0; }
</style>
