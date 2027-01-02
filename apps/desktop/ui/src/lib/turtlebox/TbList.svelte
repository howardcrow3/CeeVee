<!-- Turtlebox list (v0.10). One list and table control for every Turtlebox app. Rules and API: docs/LIST.md.
     Svelte 5. Copy this file, js/tb-list.js and js/tb-list.d.ts into one folder of the app, with css/list.css. -->
<script module lang="ts">
  let uid = 0;
</script>

<script lang="ts" generics="T">
  import { tick, type Snippet } from 'svelte';
  import {
    ROW_HEIGHT, VIRTUAL_THRESHOLD, ariaSort, cellText, columnValue, countText, groupActive, groupRuns, keyAction, listState, moveIndex, nextSort,
    plural, pruneSelection, scrollToIndex, selectRange, sortRows, selectedText, selectionState, toggleAll, toggleKey, viewRows, windowRange,
    type Column, type Density, type Group, type Key, type Sort,
  } from './tb-list.js';

  type Noun = string | { one: string; many: string };
  let {
    rows,
    columns,
    key = (r: T) => (r as { id: Key }).id,
    label,
    noun = 'row',
    sort = $bindable(null),
    query = $bindable(''),
    search = true,
    filter,
    match,
    group,
    selectable = false,
    selected = $bindable(new Set<Key>()),
    open = $bindable(null),
    expanded = $bindable(null),
    onopen,
    onedit,
    onclearfilters,
    onretry,
    loading = false,
    error = '',
    emptyTitle,
    emptyBody = '',
    density = 'compact',
    virtual = 'auto',
    maxHeight,
    rowClass,
    rowLabel,
    detailTitle,
    tools,
    bulk,
    empty,
    detail,
    newRow,
    actions,
    expand,
  }: {
    rows: readonly T[];
    columns: Column<T>[];
    key?: (row: T) => Key;
    label: string;
    noun?: Noun;
    sort?: Sort | null;
    query?: string;
    /** true for a search box, a string for its placeholder, false for none. */
    search?: boolean | string;
    /** The app's own filters (dates, chips, menus). Rows it rejects count as hidden, not missing. */
    filter?: (row: T) => boolean;
    /** The app's own search, in place of the built-in one: true when a row matches the query. */
    match?: (row: T, query: string) => boolean;
    /** Show rows under group headers (such as days) while sorted by nothing or by group.sortBy. Turns off the virtual window. */
    group?: Group<T>;
    selectable?: boolean;
    selected?: Set<Key>;
    open?: Key | null;
    expanded?: Key | null;
    onopen?: (row: T) => void;
    onedit?: (row: T, column: Column<T>, value: string) => void;
    onclearfilters?: () => void;
    onretry?: () => void;
    loading?: boolean;
    error?: string;
    emptyTitle?: string;
    emptyBody?: string;
    density?: Density;
    virtual?: boolean | 'auto';
    maxHeight?: string;
    rowClass?: (row: T) => string;
    rowLabel?: (row: T) => string;
    detailTitle?: (row: T) => string;
    tools?: Snippet;
    bulk?: Snippet<[Key[], () => void]>;
    empty?: Snippet;
    detail?: Snippet<[T, () => void]>;
    /** A blank row at the top of the list to type a new item into (docs/DATA-ENTRY.md). Render one
     *  `<td>` per column id given, in order, so its cells line up with the columns below. Shown
     *  whenever the list isn't loading, including when it is empty. */
    newRow?: Snippet<[string[]]>;
    actions?: Snippet<[T]>;
    expand?: Snippet<[T]>;
  } = $props();

  const id = `tb-list-${++uid}`;
  const many = (n: Noun) => (typeof n === 'string' ? `${n}s` : n.many);

  let scroller = $state<HTMLDivElement>();
  let body = $state<HTMLElement>();
  let headBox = $state<HTMLInputElement>();
  let scrollTop = $state(0);
  let viewport = $state(0);
  let active = $state<Key | null>(null);
  let anchor: Key | null = null;

  const cols = $derived(columns.filter((c) => !c.hidden));
  const filtered = $derived(filter ? rows.filter(filter) : rows);
  const shown = $derived(match && query.trim() ? sortRows(filtered.filter((r) => match(r, query)), columns, sort) : viewRows(filtered, columns, { query: match ? '' : query, sort }));
  const keys = $derived(shown.map(key));
  const phase = $derived(listState({ loading, error, total: rows.length, shown: shown.length }));
  const selState = $derived(selectionState(selected, keys));
  const editable = $derived(cols.some((c) => c.edit) && !!onedit);
  const openable = $derived(!!detail || !!onopen);
  const rowH = $derived(ROW_HEIGHT[density] ?? ROW_HEIGHT.compact);
  const grouped = $derived(groupActive(group, sort));
  /** Index of each group's first row, with its header text. */
  const heads = $derived.by(() => {
    const m = new Map<number, { key: string; label: string; total: string }>();
    if (!grouped || !group) return m;
    for (const g of groupRuns(shown, group.by)) m.set(g.start, { key: g.key, label: group.label ? group.label(g.key, g.rows) : g.key, total: group.total ? group.total(g.key, g.rows) : '' });
    return m;
  });
  /** Cell index (counting the pick column) the group total lines up under, or -1. */
  const totalAt = $derived.by(() => {
    const i = group?.totalColumn ? cols.findIndex((c) => c.id === group.totalColumn) : -1;
    return i < 0 ? -1 : i + (selectable ? 1 : 0);
  });
  const virtualOn = $derived((virtual === true || (virtual === 'auto' && shown.length > VIRTUAL_THRESHOLD)) && expanded == null && !grouped);
  const range = $derived(virtualOn ? windowRange({ count: shown.length, rowHeight: rowH, scrollTop: Math.max(0, scrollTop - 28), viewport }) : { start: 0, end: shown.length, top: 0, bottom: 0 });
  const visible = $derived(shown.slice(range.start, range.end));
  const span = $derived(cols.length + (selectable ? 1 : 0) + (actions ? 1 : 0));
  const activeIndex = $derived(active == null ? -1 : keys.indexOf(active));
  const tabKey = $derived(activeIndex >= 0 ? active : (keys[range.start] ?? null));
  const openRow = $derived(open == null ? null : (rows.find((r) => key(r) === open) ?? null));
  const filtersOn = $derived(!!filter && filtered.length < rows.length);
  const height = $derived(maxHeight ?? (virtualOn ? 'calc(100vh - 220px)' : undefined));

  // Forget selected and open rows that are gone after a reload or a delete.
  $effect(() => {
    const all = rows.map(key);
    const kept = pruneSelection(selected, all);
    if (kept !== selected) selected = kept;
    if (open != null && !all.includes(open)) open = null;
  });
  // Track the scroll box height for the virtual window. Without ResizeObserver (old WebViews, tests) it is read on scroll.
  $effect(() => {
    const el = scroller;
    if (!el) return;
    viewport = el.clientHeight;
    if (typeof globalThis.ResizeObserver === 'undefined') return;
    const ro = new globalThis.ResizeObserver(() => (viewport = el.clientHeight));
    ro.observe(el);
    return () => ro.disconnect();
  });
  $effect(() => {
    if (headBox) headBox.indeterminate = selState === 'some';
  });

  const str = (k: Key) => String(k);
  function rowEl(k: Key) {
    const want = str(k);
    for (const el of body?.querySelectorAll<HTMLElement>('tr[data-key]') ?? []) if (el.dataset.key === want) return el;
    return null;
  }

  async function focusRow(index: number) {
    const k = keys[index];
    if (k == null) return;
    active = k;
    if (virtualOn && scroller) {
      const to = scrollToIndex({ index, rowHeight: rowH, scrollTop: scroller.scrollTop, viewport: scroller.clientHeight, offset: 28 });
      if (to != null) {
        scroller.scrollTop = to;
        scrollTop = to;
      }
    }
    await tick();
    const el = rowEl(k);
    el?.focus({ preventScroll: virtualOn });
    if (!virtualOn) el?.scrollIntoView?.({ block: 'nearest' });
  }

  function openAt(row: T) {
    if (!openable) return;
    open = key(row);
    onopen?.(row);
  }

  function clearSelection() {
    selected = new Set();
    anchor = null;
  }

  function onRowClick(e: MouseEvent, row: T) {
    const k = key(row);
    active = k;
    const t = e.target as HTMLElement | null;
    if (t?.closest('input,button,select,textarea,a,label,summary,details,[data-no-open]')) return;
    if (selectable && e.shiftKey) {
      selected = selectRange(selected, keys, anchor ?? k, k);
      return;
    }
    if (selectable && (e.metaKey || e.ctrlKey)) {
      selected = toggleKey(selected, k);
      anchor = k;
      return;
    }
    openAt(row);
  }

  function onPick(e: MouseEvent, row: T) {
    const k = key(row);
    const box = e.currentTarget as HTMLInputElement;
    selected = e.shiftKey && anchor != null ? selectRange(selected, keys, anchor, k) : toggleKey(selected, k);
    anchor = k;
    active = k;
    box.checked = selected.has(k);
  }

  function onKey(e: KeyboardEvent) {
    const a = keyAction(e, { selectable, editable });
    if (!a || keys.length === 0) return;
    const here = activeIndex;
    switch (a.type) {
      case 'move': {
        const page = Math.max(1, Math.floor((scroller?.clientHeight ?? 300) / rowH) - 1);
        const next = moveIndex(here, keys.length, a.to, page);
        if (a.extend) {
          if (anchor == null) anchor = keys[Math.max(0, here)];
          selected = selectRange(selected, keys, anchor, keys[next]);
        } else {
          anchor = keys[next];
        }
        if (open != null && !a.extend) {
          const row = shown[next];
          if (row) openAt(row);
        }
        focusRow(next);
        break;
      }
      case 'toggle':
        if (here < 0) return;
        selected = toggleKey(selected, keys[here]);
        anchor = keys[here];
        break;
      case 'open':
        if (here < 0 || !openable) return;
        openAt(shown[here]);
        break;
      case 'all':
        selected = toggleAll(selected, keys, selState !== 'all');
        break;
      case 'clear':
        if (selected.size > 0) clearSelection();
        else if (open != null) open = null;
        else return;
        break;
      case 'edit': {
        if (here < 0) return;
        rowEl(keys[here])?.querySelector<HTMLElement>('.tb-list-edit')?.focus();
        break;
      }
    }
    e.preventDefault();
  }

  function editValue(col: Column<T>, row: T) {
    const v = columnValue(col, row);
    return v == null ? '' : String(v);
  }
  function commit(e: Event, row: T, col: Column<T>) {
    const el = e.currentTarget as HTMLInputElement;
    if (el.value !== editValue(col, row)) onedit?.(row, col, el.value);
  }
  function editKey(e: KeyboardEvent, row: T, col: Column<T>) {
    const el = e.currentTarget as HTMLInputElement;
    if (e.key === 'Escape') {
      el.value = editValue(col, row);
      e.stopPropagation();
      e.preventDefault();
      rowEl(key(row))?.focus();
    } else if (e.key === 'Enter' && el.tagName === 'INPUT') {
      e.preventDefault();
      e.stopPropagation();
      el.blur();
      rowEl(key(row))?.focus();
    }
  }
  const optValue = (o: string | { value: string; label: string }) => (typeof o === 'string' ? o : o.value);
  const optLabel = (o: string | { value: string; label: string }) => (typeof o === 'string' ? o : o.label);
  const align = (c: Column<T>) => (c.align === 'right' ? 'tb-list-r' : c.align === 'center' ? 'tb-list-c' : '');

  function searchKey(e: KeyboardEvent) {
    if (e.key === 'Escape' && query) {
      query = '';
      e.preventDefault();
    } else if (e.key === 'ArrowDown' && keys.length > 0) {
      e.preventDefault();
      focusRow(activeIndex >= 0 ? activeIndex : 0);
    }
  }
</script>

<div class="tb-list" data-density={density} aria-busy={loading}>
  {#if tools || search !== false}
    <div class="tb-list-bar">
      {#if tools}<div class="tb-list-tools">{@render tools()}</div>{/if}
      {#if search !== false}
        <div class="tb-list-search">
          <input type="search" aria-label={`Search ${label}`} aria-controls={id} placeholder={typeof search === 'string' ? search : 'Search'} bind:value={query} onkeydown={searchKey} />
          {#if query}<button type="button" aria-label="Clear the search box" onclick={() => (query = '')}>×</button>{/if}
        </div>
      {/if}
      <span class="tb-list-count" role="status" aria-live="polite">{phase === 'loading' ? 'Loading…' : countText(shown.length, rows.length, noun)}</span>
    </div>
  {/if}

  {#if selectable && selected.size > 0}
    <div class="tb-list-bulk" role="region" aria-label={`Selected ${many(noun)}`}>
      <b>{selectedText(selected, keys)}</b>
      {#if bulk}{@render bulk([...selected], clearSelection)}{/if}
      <button type="button" class="tb-list-clear" onclick={clearSelection}>Clear selection</button>
    </div>
  {/if}

  <div class="tb-list-split" data-detail={!!(detail && openRow)}>
    <div class="tb-list-scroll" bind:this={scroller} style:--tb-list-max={height} onscroll={(e) => { scrollTop = e.currentTarget.scrollTop; viewport = e.currentTarget.clientHeight; }}>
      <table
        {id}
        class="tb-list-table"
        role="grid"
        aria-label={label}
        aria-rowcount={shown.length + 1}
        aria-multiselectable={selectable || undefined}
        aria-readonly={!editable || undefined}
        data-openable={openable}>
        <thead>
          <tr aria-rowindex={1}>
            {#if selectable}
              <th class="tb-list-pick" scope="col">
                <input type="checkbox" bind:this={headBox} aria-label={`Select all shown ${many(noun)}`} checked={selState === 'all'} disabled={keys.length === 0} title={keys.length === 0 ? `No ${many(noun)} to select` : undefined} onchange={(e) => (selected = toggleAll(selected, keys, e.currentTarget.checked))} />
              </th>
            {/if}
            {#each cols as col (col.id)}
              <th scope="col" class={align(col)} style:width={col.width} aria-sort={col.sortable === false ? undefined : ariaSort(sort, col)}>
                {#if col.sortable === false}{col.label}{:else}<button type="button" class="tb-list-sort" onclick={() => (sort = nextSort(sort, col))}>{col.label}</button>{/if}
              </th>
            {/each}
            {#if actions}<th class="tb-list-acts" scope="col"><span class="tb-list-sr">Actions</span></th>{/if}
          </tr>
        </thead>
        <!-- Keys bubble up from the focused row (role="row" inside role="grid"), so the body is the one place to handle them. -->
        <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
        <tbody bind:this={body} onkeydown={onKey}>
          {#if newRow && phase !== 'loading'}
            <tr class="tb-list-new" data-testid="tb-list-new">
              {#if selectable}<td class="tb-list-pick"></td>{/if}
              {@render newRow(cols.map((c) => c.id))}
              {#if actions}<td class="tb-list-acts"></td>{/if}
            </tr>
          {/if}
          {#if phase === 'loading'}
            {#each [0, 1, 2, 3, 4, 5] as n (n)}
              <tr class="tb-list-skel" aria-hidden="true">{#each Array.from({ length: span }, (_, i) => i) as c (c)}<td><i></i></td>{/each}</tr>
            {/each}
          {:else if phase !== 'ready'}
            <tr class="tb-list-state" data-state={phase}>
              <td colspan={span}>
                <div class="tb-list-msg" role={phase === 'error' ? 'alert' : undefined}>
                  {#if phase === 'error'}
                    <b>Could not load {many(noun)}</b>
                    <p>{error}</p>
                    {#if onretry}<div class="tb-list-msg-acts"><button type="button" onclick={onretry}>Try again</button></div>{/if}
                  {:else if phase === 'empty'}
                    {#if empty}{@render empty()}{:else}
                      <b>{emptyTitle ?? `No ${many(noun)} yet`}</b>
                      {#if emptyBody}<p>{emptyBody}</p>{/if}
                    {/if}
                  {:else}
                    <b>Nothing matches</b>
                    <p>{query && filtersOn ? `No ${many(noun)} match the search and filters.` : query ? `No ${many(noun)} match “${query}”.` : `The filters hide all ${plural(rows.length, noun)}.`}</p>
                    <div class="tb-list-msg-acts">
                      {#if query}<button type="button" onclick={() => (query = '')}>Clear search</button>{/if}
                      {#if filtersOn && onclearfilters}<button type="button" onclick={onclearfilters}>Clear filters</button>{/if}
                    </div>
                  {/if}
                </div>
              </td>
            </tr>
          {:else}
            {#if range.top > 0}<tr class="tb-list-spacer" aria-hidden="true"><td colspan={span} style:height={`${range.top}px`}></td></tr>{/if}
            {#each visible as row, i (key(row))}
              {@const k = key(row)}
              {@const idx = range.start + i}
              {@const head = heads.get(idx)}
              {#if head}
                <tr class="tb-list-group" data-group={head.key}>
                  {#if head.total && totalAt >= 0}
                    <th scope="rowgroup" colspan={totalAt}><span class="tb-list-group-label">{head.label}</span></th>
                    <td class="tb-list-group-total tb-list-r">{head.total}</td>
                    {#if span - totalAt - 1 > 0}<td colspan={span - totalAt - 1}></td>{/if}
                  {:else}
                    <th scope="rowgroup" colspan={span}><span class="tb-list-group-label">{head.label}</span>{#if head.total}<span class="tb-list-group-total tb-list-float">{head.total}</span>{/if}</th>
                  {/if}
                </tr>
              {/if}
              <tr
                class={['tb-list-row', rowClass?.(row)]}
                data-key={str(k)}
                aria-rowindex={idx + 2}
                aria-selected={selectable ? selected.has(k) : undefined}
                data-active={active === k}
                data-open={open === k}
                tabindex={tabKey === k ? 0 : -1}
                onclick={(e) => onRowClick(e, row)}
                onfocus={() => (active = k)}>
                {#if selectable}
                  <td class="tb-list-pick"><input type="checkbox" tabindex="-1" aria-label={`Select ${rowLabel ? rowLabel(row) : cellText(cols[0], row)}`} checked={selected.has(k)} onclick={(e) => onPick(e, row)} /></td>
                {/if}
                {#each cols as col (col.id)}
                  <td class={[align(col), col.nowrap !== false && !col.edit && !col.cell && 'tb-list-nowrap']} title={col.nowrap !== false && !col.edit && !col.cell ? cellText(col, row) : undefined}>
                    {#if col.cell}
                      {@render (col.cell as Snippet<[T]>)(row)}
                    {:else if col.edit && onedit}
                      {#if col.edit.kind === 'select'}
                        <select class="tb-list-edit" aria-label={`${col.label} for ${rowLabel ? rowLabel(row) : cellText(cols[0], row)}`} value={editValue(col, row)} onchange={(e) => commit(e, row, col)} onkeydown={(e) => editKey(e, row, col)}>
                          {#each col.edit.options ?? [] as o (optValue(o))}<option value={optValue(o)}>{optLabel(o)}</option>{/each}
                        </select>
                      {:else}
                        <input class="tb-list-edit" list={col.edit.kind === 'combo' ? `${id}-${col.id}` : undefined} placeholder={col.edit.placeholder ?? ''} aria-label={`${col.label} for ${rowLabel ? rowLabel(row) : cellText(cols[0], row)}`} value={editValue(col, row)} onchange={(e) => commit(e, row, col)} onkeydown={(e) => editKey(e, row, col)} />
                      {/if}
                    {:else}
                      {cellText(col, row)}
                    {/if}
                  </td>
                {/each}
                {#if actions}<td class="tb-list-acts">{@render actions(row)}</td>{/if}
              </tr>
              {#if expand && expanded === k}
                <tr class="tb-list-expand"><td colspan={span}>{@render expand(row)}</td></tr>
              {/if}
            {/each}
            {#if range.bottom > 0}<tr class="tb-list-spacer" aria-hidden="true"><td colspan={span} style:height={`${range.bottom}px`}></td></tr>{/if}
          {/if}
        </tbody>
      </table>
      {#each cols.filter((c) => c.edit?.kind === 'combo') as col (col.id)}
        <datalist id={`${id}-${col.id}`}>{#each col.edit?.options ?? [] as o (optValue(o))}<option value={optValue(o)}>{optLabel(o)}</option>{/each}</datalist>
      {/each}
    </div>
    {#if detail && openRow}
      <aside class="tb-list-detail" aria-label={detailTitle ? detailTitle(openRow) : 'Details'}>
        <div class="tb-list-detail-head">
          <span>{detailTitle ? detailTitle(openRow) : ''}</span>
          <button type="button" class="tb-list-iconbtn" aria-label="Close details" onclick={() => (open = null)}>×</button>
        </div>
        {@render detail(openRow, () => (open = null))}
      </aside>
    {/if}
  </div>
</div>
