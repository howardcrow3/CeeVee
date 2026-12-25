<!-- Turtlebox card list (v0.11). Grouped, softly raised cards for accounts, loans, goals and banks. Rules and API: docs/CARDS.md.
     Svelte 5. Copy this file, js/tb-cards.js and js/tb-cards.d.ts into one folder of the app, with css/cards.css. -->
<script lang="ts" generics="T extends CardItem">
  import { untrack, type Snippet } from 'svelte';
  import { slide } from 'svelte/transition';
  import { flip } from 'svelte/animate';
  import { cubicOut } from 'svelte/easing';
  import {
    barSegments, countText, hue, initials, itemLabel, moveBefore, moveKey, percent, progressTone, readState, sparkPath,
    toggleClosed, tone, writeState,
    type CardGroup, type CardItem, type CardProgress, type Key, type Noun,
  } from './tb-cards.js';

  let {
    groups,
    label,
    noun = 'item',
    storageKey,
    collapsible = true,
    reorder = false,
    size = 'default',
    open = $bindable(null),
    onopen,
    onorder,
    loading = false,
    emptyTitle = 'Nothing here yet',
    emptyBody = '',
    lead,
    actions,
    detail,
    headTools,
    empty,
  }: {
    groups: CardGroup<T>[];
    /** What the whole list is, for screen readers: "Accounts", "Loans". */
    label: string;
    noun?: Noun;
    /** Remembers which groups are closed and their order (localStorage). */
    storageKey?: string;
    collapsible?: boolean;
    /** Lets people drag groups (or use arrow keys on the handle) to reorder them. */
    reorder?: boolean;
    /** 'large' makes the medallion 56px, for illustrated goals. */
    size?: 'default' | 'large';
    /** The opened card's key, when `detail` is given. */
    open?: Key | null;
    /** Called when a card is clicked or Enter is pressed on it (and there is no `detail`). */
    onopen?: (item: T) => void;
    onorder?: (keys: string[]) => void;
    loading?: boolean;
    emptyTitle?: string;
    emptyBody?: string;
    lead?: Snippet<[T]>;
    actions?: Snippet<[T]>;
    detail?: Snippet<[T]>;
    headTools?: Snippet<[CardGroup<T>]>;
    empty?: Snippet;
  } = $props();

  const store = typeof localStorage === 'undefined' ? null : localStorage;
  const saved = untrack(() => readState(store, storageKey));
  let order = $state<string[]>(saved.order);
  let closed = $state<string[]>(saved.closed);
  function remember() {
    writeState(store, storageKey, { order, closed });
  }

  let shown = $derived.by(() => {
    if (!reorder || !order.length) return groups;
    const rank = (k: string) => {
      const i = order.indexOf(k);
      return i < 0 ? Number.MAX_SAFE_INTEGER : i;
    };
    return [...groups].sort((a, b) => rank(a.key) - rank(b.key));
  });
  let total = $derived(groups.reduce((n, g) => n + g.items.length, 0));

  function toggle(k: string) {
    if (!collapsible) return;
    closed = toggleClosed(closed, k);
    remember();
  }
  function setOrder(keys: string[]) {
    order = keys;
    remember();
    onorder?.(keys);
  }
  let dragging = $state<string | null>(null);

  function activate(item: T) {
    if (detail) open = open === item.key ? null : item.key;
    else onopen?.(item);
  }
  const openable = $derived(Boolean(detail || onopen));

  function barStyle(p: CardProgress) {
    const s = barSegments(p.value);
    return `--v:${s.fill}`;
  }
</script>

{#snippet bar(p: CardProgress, label: string)}
  {@const seg = barSegments(p.value)}
  <div
    class="tb-cards-bar"
    data-tone={progressTone(p)}
    data-zero={seg.fill === 0 ? '' : undefined}
    role="progressbar"
    aria-label={label}
    aria-valuemin="0"
    aria-valuemax="100"
    aria-valuenow={Math.min(100, percent(p.value))}
    aria-valuetext={p.label ?? `${percent(p.value)}%`}
    style={barStyle(p)}
  >
    <i></i>{#if seg.over > 0}<i class="tb-over" style={`--v:${seg.over}`}></i>{/if}
  </div>
{/snippet}

<div class="tb-cards" class:tb-large={size === 'large'} role="region" aria-label={label} aria-busy={loading || undefined}>
  {#if loading && total === 0}
    <section class="tb-cards-group" aria-hidden="true">
      <div class="tb-cards-head"><span class="tb-cards-toggle"><span class="tb-cards-title">Loading…</span></span></div>
      <ul class="tb-cards-list">
        {#each [0, 1, 2] as i (i)}
          <li class="tb-card tb-skel"><span class="tb-card-lead"></span><span class="tb-card-main"><span class="tb-card-title"></span><span class="tb-card-details"></span></span></li>
        {/each}
      </ul>
    </section>
  {:else if groups.length === 0}
    <div class="tb-cards-empty" role="status">
      <b>{emptyTitle}</b>
      {#if emptyBody}<p>{emptyBody}</p>{/if}
      {@render empty?.()}
    </div>
  {:else}
    {#each shown as g (g.key)}
      {@const isOpen = !collapsible || !closed.includes(g.key)}
      <section
        class="tb-cards-group"
        class:tb-lifted={dragging === g.key}
        class:tb-inverse={g.inverse}
        aria-label={g.title}
        data-group={g.key}
        style={g.color ? `--spark:${g.color}` : undefined}
        animate:flip={{ duration: 260, easing: cubicOut }}
        ondragover={reorder
          ? (e) => {
              e.preventDefault();
              if (dragging && dragging !== g.key) order = moveBefore(shown.map((x) => x.key), dragging, g.key);
            }
          : undefined}
        ondrop={reorder
          ? (e) => {
              e.preventDefault();
              dragging = null;
              setOrder(order);
            }
          : undefined}
      >
        <header class="tb-cards-head">
          {#if reorder}
            <span
              class="tb-cards-handle"
              draggable="true"
              role="button"
              tabindex="0"
              title="Drag to reorder, or use the arrow keys"
              aria-label={`Move ${g.title}`}
              ondragstart={(e) => {
                dragging = g.key;
                e.dataTransfer?.setData('text/plain', g.key);
              }}
              ondragend={() => {
                dragging = null;
                setOrder(order.length ? order : shown.map((x) => x.key));
              }}
              onkeydown={(e) => {
                if (e.key === 'ArrowUp' || e.key === 'ArrowDown') {
                  e.preventDefault();
                  setOrder(moveKey(shown.map((x) => x.key), g.key, e.key === 'ArrowUp' ? -1 : 1));
                }
              }}>⋮⋮</span>
          {/if}
          <button
            type="button"
            class="tb-cards-toggle"
            aria-expanded={collapsible ? isOpen : undefined}
            aria-disabled={collapsible ? undefined : 'true'}
            onclick={() => toggle(g.key)}
          >
            {#if collapsible}
              <svg class="tb-cards-chev" class:tb-open={isOpen} viewBox="0 0 12 12" aria-hidden="true"><path d="M4.5 2.5 8 6l-3.5 3.5" /></svg>
            {/if}
            <i class="tb-cards-dot" style={g.color ? `--dot:${g.color}` : undefined}></i>
            <span class="tb-cards-title">{g.title}</span>
            <span class="tb-cards-count">{countText(g.items.length, noun)}</span>
            {#if g.note}<span class="tb-cards-note" data-tone={tone(g.noteTone)}>{g.note}</span>{/if}
          </button>
          <span class="tb-cards-headtools">
            {@render headTools?.(g)}
            {#if g.total}<span class="tb-cards-total">{g.total}</span>{/if}
          </span>
        </header>
        {#if g.progress}
          <div class="tb-cards-headbar">{@render bar(g.progress, `${g.title} progress`)}</div>
        {/if}
        {#if isOpen}
          <div transition:slide={{ duration: 240, easing: cubicOut }}>
            {#if g.items.length === 0}
              <p class="tb-cards-empty-row">{g.emptyText ?? 'Nothing in this group yet.'}</p>
            {:else}
              <ul class="tb-cards-list" aria-label={g.title}>
                {#each g.items as item (item.key)}
                  {@const opened = detail && open === item.key}
                  <li
                    class="tb-card"
                    class:tb-open={opened}
                    class:tb-muted={item.muted}
                    class:tb-openable={openable}
                    data-key={item.key}
                  >
                    {#if openable}
                      <button
                        type="button"
                        class="tb-card-hit"
                        aria-label={itemLabel(item)}
                        aria-expanded={detail ? Boolean(opened) : undefined}
                        onclick={() => activate(item)}
                      ></button>
                    {/if}
                    {#if lead}
                      <span class="tb-card-lead tb-plain">{@render lead(item)}</span>
                    {:else if item.image}
                      <span class="tb-card-lead tb-plain"><img src={item.image} alt="" /></span>
                    {:else}
                      <span class="tb-card-lead" style={`--h:${item.hue ?? hue(item.title)}`} aria-hidden="true">{initials(item.title)}</span>
                    {/if}
                    <span class="tb-card-main">
                      <span class="tb-card-title">{item.title}{#if item.badge}<span class="tb-card-badge">{item.badge}</span>{/if}</span>
                      {#if item.chip || item.details?.length}
                        <span class="tb-card-details">
                          {#if item.chip}<span class="tb-chip" data-tone={tone(item.chip.tone)}><i></i>{item.chip.label}</span>{/if}
                          {#each (item.details ?? []).filter(Boolean) as d, i (i)}<span>{d}</span>{/each}
                        </span>
                      {/if}
                    </span>
                    {#if item.spark && item.spark.length > 1}
                      {@const sp = sparkPath(item.spark)}
                      <span class="tb-card-trend">
                        <svg class="tb-card-spark" viewBox="0 0 84 26" aria-hidden="true" preserveAspectRatio="none"><path class="tb-area" d={sp.area} /><path d={sp.line} /></svg>
                      </span>
                    {/if}
                    <span class="tb-card-side">
                      {#if item.amount}<span class="tb-card-amount" data-tone={item.amountTone ? tone(item.amountTone) : undefined}>{item.amount}</span>{/if}
                      {#if item.amountNote}<span class="tb-card-amountnote">{item.amountNote}</span>{/if}
                    </span>
                    {#if actions || openable}
                      <span class="tb-card-actions">
                        {@render actions?.(item)}
                        {#if openable}<svg class="tb-card-go" viewBox="0 0 12 12" aria-hidden="true"><path d="M4.5 2.5 8 6l-3.5 3.5" /></svg>{/if}
                      </span>
                    {/if}
                    {#if item.progress}
                      <span class="tb-card-bar">
                        {@render bar(item.progress, `${item.title} progress`)}
                        {#if item.progress.label}<span class="tb-card-barlabel">{item.progress.label}</span>{/if}
                      </span>
                    {/if}
                    {#if opened}
                      <div class="tb-card-detail" transition:slide={{ duration: 220, easing: cubicOut }}>{@render detail?.(item)}</div>
                    {/if}
                  </li>
                {/each}
              </ul>
            {/if}
          </div>
        {/if}
      </section>
    {/each}
  {/if}
</div>
