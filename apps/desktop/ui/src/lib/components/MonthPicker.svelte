<script lang="ts">
  // Month and year, no day. Two plain menus, because the browser's own month box is missing on Mac.
  import { formatMonth, monthNames, parseMonth, yearChoices } from '$lib/months';

  let { value = $bindable(''), label, onchange }: { value: string; label: string; onchange?: () => void } = $props();

  const parsed = $derived(parseMonth(value));
  // A month picked before a year is kept here until the year arrives.
  let heldMonth = $state('');
  const year = $derived(parsed?.year ?? '');
  const month = $derived(year === '' ? heldMonth : (parsed?.month ?? ''));
  const years = $derived(yearChoices(new Date(), year));

  function set(y: string, m: string) {
    heldMonth = y === '' ? m : '';
    value = formatMonth({ year: y, month: y === '' ? '' : m });
    onchange?.();
  }
</script>

<div class="mp" role="group" aria-label={label}>
  <select aria-label="{label}, month" value={month} onchange={(e) => set(year, e.currentTarget.value)}>
    <option value="">Month</option>
    {#each monthNames as n, i (n)}<option value={String(i + 1).padStart(2, '0')}>{n}</option>{/each}
  </select>
  <select aria-label="{label}, year" value={year} onchange={(e) => set(e.currentTarget.value, month)}>
    <option value="">Year</option>
    {#each years as y (y)}<option value={y}>{y}</option>{/each}
  </select>
  {#if parsed === null}<span class="was">Was “{value}”. Pick a month and year to replace it.</span>{/if}
</div>

<style>
  .mp { display: flex; gap: 6px; flex-wrap: wrap; align-items: center; }
  select { flex: 1 1 90px; min-width: 0; }
  .was { flex-basis: 100%; font-size: 11.5px; color: var(--muted); }
</style>
