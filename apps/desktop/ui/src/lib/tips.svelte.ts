import { untrack } from 'svelte';
import { setup } from '$lib/setup-ui.svelte';
import { daysBetween, localDay, mayShow, readMemory, tips, type Tip, type TipId, type TipMemory } from '$lib/tips';

const KEY = 'ceevee.tips';

function load(): TipMemory {
  let raw: string | null = null;
  try {
    raw = localStorage.getItem(KEY);
  } catch {
    // Storage can be blocked; tips then last for this visit.
  }
  return readMemory(raw, localDay());
}

export const tipUi = $state<{ memory: TipMemory; showing: Tip | null }>({ memory: load(), showing: null });

function keep(): void {
  try {
    localStorage.setItem(KEY, JSON.stringify(tipUi.memory));
  } catch {
    // Storage can be blocked.
  }
}
// Remember the first day, which the later tips count from.
keep();

/** Call at the moment a tip would help. It shows if the rules in `mayShow` allow it, and is ignored if not. */
export function tip(id: TipId): void {
  // Pages call this from effects, which must not run again because a tip opened or closed.
  untrack(() => {
    const today = localDay();
    if (!mayShow(id, tipUi.memory, { today, setupFinished: setup.finished, showing: tipUi.showing !== null })) return;
    tipUi.showing = tips.find((t) => t.id === id) ?? null;
    tipUi.memory.seen = [...tipUi.memory.seen, id];
    tipUi.memory.last = today;
    keep();
  });
}

// eslint-disable-next-line svelte/prefer-svelte-reactivity -- only counts; nothing on screen reads it
const counts = new Map<string, number>();
/** Like `tip`, once this has been called `n` times since CeeVee opened. */
export function tipAfter(id: TipId, n: number): void {
  const c = (counts.get(id) ?? 0) + 1;
  counts.set(id, c);
  if (c >= n) tip(id);
}

export const daysOfUse = (): number => daysBetween(tipUi.memory.since, localDay());

export function closeTip(): void {
  tipUi.showing = null;
}

export function setTips(on: boolean): void {
  tipUi.memory.on = on;
  if (!on) closeTip();
  keep();
}
