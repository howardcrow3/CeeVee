<script lang="ts">
  import { plainError } from '$lib/errors';
  import { onMount } from 'svelte';
  import { commands, type BoardResult, type FollowedBoard } from '$lib/bindings';
  import { addLabel, methodLine, resultTitle } from '$lib/jobboards';

  let { onchange = () => {} }: { onchange?: () => void } = $props();

  let input = $state('');
  let busy = $state(false);
  let error = $state('');
  let result = $state<BoardResult | null>(null);
  let followed = $state<FollowedBoard[]>([]);

  async function load() {
    const r = await commands.listJobBoards().catch(() => null);
    if (r && r.status === 'ok') followed = r.data;
  }
  onMount(load);

  async function add() {
    error = '';
    result = null;
    busy = true;
    const r = await commands.addJobBoard(input.trim());
    busy = false;
    if (r.status !== 'ok') {
      error = plainError(r.error).text;
      return;
    }
    result = r.data;
    input = '';
    await load();
    onchange();
  }

  async function stop(f: FollowedBoard) {
    const r = await commands.removeJobBoard(f.domain);
    if (r.status === 'ok') await load();
    else error = plainError(r.error).text;
  }

  function open(url: string) {
    void commands.openPosting(url);
  }
</script>

<section class="form" aria-label="Add a job board">
  <label>
    Job site or saved search
    <input
      placeholder="For example indeed.com, linkedin.com, or a link to a search"
      bind:value={input}
      onkeydown={(e) => e.key === 'Enter' && input.trim() && add()}
    />
  </label>
  <p class="note">Paste any job site. CeeVee reads it directly when it can, reads the job alert emails the site sends you when it must, and tells you plainly when it cannot follow it yet. You can also tell CeeVee in chat, such as "add Indeed".</p>
  <div class="row"><button onclick={add} disabled={busy || input.trim() === ''} title={input.trim() === '' ? 'Paste a job board link first' : ''}>{addLabel(busy)}</button></div>
</section>

{#if error}<p role="alert">{error}</p>{/if}
{#if result}
  <div class="result" role="status" class:no={result.method === 'unsupported'}>
    {#if resultTitle(result)}<b>{resultTitle(result)}</b>{/if}
    <p>{result.message}</p>
    {#if result.steps.length}
      <ol>
        {#each result.steps as step (step)}<li>{step}</li>{/each}
      </ol>
      {#if result.open_url}
        <div class="row"><button class="ghost" onclick={() => open(result!.open_url!)}>Open {result.name}</button></div>
      {/if}
    {/if}
    {#if result.extension_too}
      <p class="note">With the CeeVee browser extension, jobs on a {result.name} search you open yourself can also be sent to CeeVee.</p>
    {/if}
  </div>
{/if}

{#if followed.length > 0}
  <ul class="list" aria-label="Followed job sites">
    {#each followed as f (f.domain)}
      <li>
        <div class="text"><b>{f.name}</b><span class="note">{methodLine(f.method)}</span></div>
        <button class="ghost" onclick={() => stop(f)}>Stop following</button>
      </li>
    {/each}
  </ul>
{/if}

<style>
  .form { display: flex; flex-direction: column; gap: 8px; max-width: 520px; padding: 12px; border: 0; box-shadow: var(--sheen), var(--elev-1); border-radius: 14px; background: var(--surface); }
  .form label { display: flex; flex-direction: column; gap: 4px; font-size: 12px; color: var(--muted); }
  .form p { margin: 0; }
  .row { display: flex; gap: 8px; }
  .result { display: flex; flex-direction: column; gap: 6px; max-width: 520px; padding: 12px; border: 0; box-shadow: var(--sheen), var(--elev-1); border-radius: 14px; background: var(--surface); }
  .result p, .result ol { margin: 0; }
  .result ol { padding-left: 18px; display: flex; flex-direction: column; gap: 4px; }
  .result.no { border-style: dashed; }
  .list { list-style: none; margin: 0; padding: 0; border: 0; box-shadow: var(--sheen), var(--elev-1); border-radius: 14px; background: var(--surface); }
  .list li { display: flex; align-items: center; justify-content: space-between; gap: 16px; padding: 8px 12px; border-bottom: 1px solid var(--line); }
  .list li:last-child { border-bottom: 0; }
  .text { display: flex; flex-direction: column; gap: 2px; min-width: 0; }
  b { color: var(--ink); font-weight: 500; }
</style>
