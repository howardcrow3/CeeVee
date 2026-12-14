<script lang="ts">
  import { commands, type JobMatch_Serialize } from '$lib/bindings';
  import { overallText, partName, scoreText } from '$lib/match';

  let { job }: { job: number } = $props();

  let match = $state<JobMatch_Serialize | null>(null);
  let error = $state('');

  // Worked out here from the posting and your profile, so it loads as soon as a job opens.
  $effect(() => {
    const id = job;
    match = null;
    error = '';
    commands.jobMatch(id).then((r) => {
      if (id !== job) return;
      if (r.status === 'ok') match = r.data;
      else error = r.error;
    });
  });
</script>

<section aria-label="Match">
  <b>Match</b>
  {#if error}<p role="alert">{error}</p>{/if}
  {#if match}
    <p class="note">{overallText(match.overall)}</p>
    <ul>
      {#each match.parts as p (p.name)}
        <li><b>{partName(p.name)}:</b> {scoreText(p.score)}<span class="note"> {p.note}</span></li>
      {/each}
    </ul>
  {/if}
</section>

<style>
  section { border-top: 1px solid var(--line); padding: 8px 0; }
  ul { margin: 4px 0; padding-left: 18px; }
  p { margin: 6px 0; }
</style>
