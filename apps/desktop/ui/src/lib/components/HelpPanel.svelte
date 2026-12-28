<script lang="ts">
  // Help beside the page: the article for what is on screen first, then search and every article.
  import { page } from '$app/state';
  import { tick } from 'svelte';
  import { commands } from '$lib/bindings';
  import { plainError } from '$lib/errors';
  import { article, articles, forPage, groups, search, spans, type Article } from '$lib/help';
  import { tips } from '$lib/tips';
  import { closeHelp, helpPanel } from '$lib/help-ui.svelte';
  import HelpText from './HelpText.svelte';

  let typed = $state('');
  let error = $state('');
  let root: HTMLElement | undefined = $state();

  const current = $derived(article(helpPanel.slug));
  const here = $derived(forPage(page.url.pathname));
  const topics = [...new Set(tips.map((t) => t.about))];
  const found = $derived(search(typed));

  // A new article starts at its top.
  $effect(() => {
    void helpPanel.slug;
    void tick().then(() => root?.closest('aside')?.scrollTo?.({ top: 0 }));
  });

  async function follow(to: string) {
    error = '';
    if (to.endsWith('.md')) helpPanel.slug = to.slice(0, -3);
    else {
      const r = await commands.openPosting(to);
      if (r.status === 'error') error = plainError(r.error).text;
    }
  }

  async function onWeb() {
    error = '';
    const r = await commands.openInfoPage('help');
    if (r.status === 'error') error = plainError(r.error).text;
  }
</script>

{#snippet list(items: Article[])}
  <ul class="list">
    {#each items as a (a.slug)}
      <li><button type="button" class="entry" onclick={() => (helpPanel.slug = a.slug)}><strong>{a.title}</strong><span>{a.summary}</span></button></li>
    {/each}
  </ul>
{/snippet}

<section bind:this={root}>
  <header>
    {#if current || helpPanel.slug === 'tips'}<button class="ghost" onclick={() => (helpPanel.slug = null)}>All help</button>{:else}<h2>Help</h2>{/if}
    <button class="ghost" aria-label="Close help" onclick={closeHelp}>Close</button>
  </header>

  {#if current}
    <article aria-label={current.title}>
      <h2>{current.title}</h2>
      {#each current.blocks as b, i (i)}
        {#if b.kind === 'heading'}<h3><HelpText spans={b.spans} onlink={follow} /></h3>
        {:else if b.kind === 'text'}<p><HelpText spans={b.spans} onlink={follow} /></p>
        {:else if b.kind === 'steps'}<ol>{#each b.items as item, n (n)}<li><HelpText spans={item} onlink={follow} /></li>{/each}</ol>
        {:else if b.kind === 'bullets'}<ul>{#each b.items as item, n (n)}<li><HelpText spans={item} onlink={follow} /></li>{/each}</ul>
        {:else if b.kind === 'table'}
          <!-- The panel is narrow, so each row reads as its own small block. -->
          <dl>
            {#each b.rows as row, r (r)}
              <div>
                <dt><HelpText spans={row[0]} onlink={follow} /></dt>
                {#each row.slice(1) as cell, c (c)}<dd>{#if row.length > 2}<span class="col"><HelpText spans={b.head[c + 1]} onlink={follow} />:</span>{/if}<HelpText spans={cell} onlink={follow} /></dd>{/each}
              </div>
            {/each}
          </dl>
        {/if}
      {/each}
    </article>
  {:else if helpPanel.slug === 'tips'}
    <article aria-label="Tips">
      <h2>Tips</h2>
      {#each topics as topic (topic)}
        <h3>{topic}</h3>
        <ul>
          {#each tips.filter((t) => t.about === topic) as t (t.id)}
            <li><HelpText spans={[...spans(t.text), { kind: 'text', text: ' ' }, { kind: 'link', text: 'Read more', to: `${t.article}.md` }]} onlink={follow} /></li>
          {/each}
        </ul>
      {/each}
    </article>
  {:else}
    <input type="search" aria-label="Search help" placeholder="Try resume, extension or license" autocomplete="off" bind:value={typed} />
    {#if typed.trim()}
      {#if found.length}{@render list(found)}{:else}<p role="status">Nothing matches. Try one word, or ask CeeVee in chat.</p>{/if}
    {:else}
      {#if here.length}
        <h3>About this page</h3>
        {@render list(here)}
      {/if}
      <h3>Tips</h3>
      <ul class="list"><li><button type="button" class="entry" onclick={() => (helpPanel.slug = 'tips')}><strong>Tips</strong><span>Small things that save time, all in one place.</span></button></li></ul>
      {#each groups as g (g)}
        <h3>{g}</h3>
        {@render list(articles.filter((a) => a.group === g))}
      {/each}
    {/if}
  {/if}
  {#if error}<p role="alert">{error}</p>{/if}
  <footer><button class="ghost" onclick={onWeb}>Open help on the web</button></footer>
</section>

<style>
  section { display: flex; flex-direction: column; gap: 12px; font-size: 13px; line-height: 1.5; color: var(--body); }
  header { display: flex; justify-content: space-between; align-items: center; gap: 8px; }
  h2 { font-size: 16px; line-height: 1.3; margin: 0; color: var(--ink); }
  h3 { font-size: 13px; font-weight: 600; margin: 8px 0 0; color: var(--ink); }
  article { display: flex; flex-direction: column; gap: 10px; overflow-wrap: anywhere; }
  p, ul, ol, dl, dd { margin: 0; }
  ul, ol { padding-left: 20px; display: flex; flex-direction: column; gap: 6px; }
  .list { list-style: none; padding: 0; gap: 2px; }
  .entry { display: flex; flex-direction: column; align-items: flex-start; gap: 1px; width: 100%; height: auto; padding: 7px 8px; border: 0; background: transparent; box-shadow: none; text-align: left; white-space: normal; font-weight: 400; color: var(--body); border-radius: 10px; }
  .entry:hover:not(:disabled) { background: var(--hover); }
  .entry strong { font-weight: 500; color: var(--ink); }
  .entry span { font-size: 12px; }
  dl { display: flex; flex-direction: column; gap: 10px; }
  dt { font-weight: 600; color: var(--ink); }
  .col { color: var(--ink); margin-right: 4px; }
  input { width: 100%; }
  footer { padding-top: 8px; }
</style>
