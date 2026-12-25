// Turtlebox card list (v0.11): the logic, with no DOM. Rules and API: docs/CARDS.md.
// A card list shows typed things a person owns or owes (accounts, loans, goals, banks) as soft,
// raised rows in groups, each group with a header and a total.

/** Tones a chip, amount or progress bar can take. */
export const TONES = ['neutral', 'accent', 'ok', 'warn', 'danger', 'info'];

/** A number from 0 to 1, whatever comes in (NaN and missing are 0). */
export function clamp01(v) {
  const n = Number(v);
  if (!Number.isFinite(n)) return 0;
  return Math.min(1, Math.max(0, n));
}

/** A tone name, or 'neutral' for anything unknown. */
export function tone(t) {
  return TONES.includes(t) ? t : 'neutral';
}

/**
 * The tone of a progress bar when the app does not set one: reached is ok, otherwise accent.
 * Set `tone` on the progress to say behind (warn) or past due (danger).
 */
export function progressTone(p) {
  if (!p) return 'neutral';
  if (p.tone) return tone(p.tone);
  return clamp01(p.value) >= 1 ? 'ok' : 'accent';
}

/**
 * The two segments of a bar: `fill` up to the target, `over` past it (a goal saved beyond its target).
 * Both are shares of the whole bar, so 1.25 draws 80% filled and 20% over.
 */
export function barSegments(v) {
  const n = Number(v);
  if (!Number.isFinite(n) || n <= 0) return { fill: 0, over: 0 };
  if (n <= 1) return { fill: n, over: 0 };
  return { fill: 1 / n, over: 1 - 1 / n };
}

/** Whole percent for a progress value, for aria-valuenow and the label. */
export function percent(v) {
  const n = Number(v);
  return Number.isFinite(n) && n > 0 ? Math.round(n * 100) : 0;
}

/** Up to two letters for a medallion: "Chase Sapphire" -> "CS", "401(k)" -> "40". */
export function initials(name) {
  const words = String(name ?? '')
    .replace(/[^\p{L}\p{N} ]+/gu, ' ')
    .trim()
    .split(/\s+/)
    .filter(Boolean);
  if (!words.length) return '?';
  if (words.length === 1) return words[0].slice(0, 2).toUpperCase();
  return (words[0][0] + words[1][0]).toUpperCase();
}

/** A steady hue (0-359) for a name, so a medallion keeps its colour between runs. */
export function hue(name) {
  let h = 2166136261;
  for (const ch of String(name ?? '')) {
    h ^= ch.codePointAt(0);
    h = Math.imul(h, 16777619);
  }
  return (h >>> 0) % 360;
}

/** How many items a group holds, as words: "1 account", "3 accounts". */
export function countText(n, noun = 'item') {
  const { one, many } = typeof noun === 'string' ? { one: noun, many: `${noun}s` } : noun;
  return `${n} ${n === 1 ? one : many}`;
}

/** Adds up `amount(item)` over the items, skipping anything not a finite number. */
export function sum(items, amount) {
  let total = 0;
  for (const it of items) {
    const v = Number(amount(it));
    if (Number.isFinite(v)) total += v;
  }
  return total;
}

/**
 * Puts items into groups by `groupOf(item)`, keeping first-seen order, then `order` (remembered keys) first.
 * Returns [{ key, items }].
 */
export function groupItems(items, groupOf, order = []) {
  const map = new Map();
  for (const it of items) {
    const k = String(groupOf(it));
    if (!map.has(k)) map.set(k, []);
    map.get(k).push(it);
  }
  const keys = [...map.keys()];
  const rank = (k) => {
    const i = order.indexOf(k);
    return i < 0 ? order.length + keys.indexOf(k) : i;
  };
  return keys.sort((a, b) => rank(a) - rank(b)).map((key) => ({ key, items: map.get(key) }));
}

/** Moves `key` one place up (by -1) or down (by 1) in `keys`; returns a new array. */
export function moveKey(keys, key, by) {
  const out = [...keys];
  const i = out.indexOf(key);
  const j = i + by;
  if (i < 0 || j < 0 || j >= out.length) return out;
  [out[i], out[j]] = [out[j], out[i]];
  return out;
}

/** Puts `key` where `target` is (drag and drop); returns a new array. */
export function moveBefore(keys, key, target) {
  if (key === target || !keys.includes(key) || !keys.includes(target)) return [...keys];
  // Takes the target's place: moving down lands after it, moving up lands before it.
  const j = keys.indexOf(target);
  const out = keys.filter((k) => k !== key);
  out.splice(j, 0, key);
  return out;
}

/** Opens or closes a group; returns the new list of closed keys. */
export function toggleClosed(closed, key) {
  return closed.includes(key) ? closed.filter((k) => k !== key) : [...closed, key];
}

/** Reads { order, closed } remembered under `storageKey`; anything broken reads as nothing. */
export function readState(storage, storageKey) {
  const none = { order: [], closed: [] };
  if (!storage || !storageKey) return none;
  try {
    const v = JSON.parse(storage.getItem(storageKey) ?? '{}');
    return {
      order: Array.isArray(v.order) ? v.order.map(String) : [],
      closed: Array.isArray(v.closed) ? v.closed.map(String) : [],
    };
  } catch {
    return none;
  }
}

/** Remembers { order, closed } under `storageKey`; a full or missing store is ignored. */
export function writeState(storage, storageKey, state) {
  if (!storage || !storageKey) return;
  try {
    storage.setItem(storageKey, JSON.stringify({ order: state.order ?? [], closed: state.closed ?? [] }));
  } catch {
    // not remembered, still applied
  }
}

/** The label a screen reader hears for a row: title, details, amount and chip in one line. */
export function itemLabel(item) {
  const bits = [item.title];
  for (const d of item.details ?? []) if (d) bits.push(d);
  if (item.amount) bits.push(item.amountNote ? `${item.amount} ${item.amountNote}` : item.amount);
  if (item.chip?.label) bits.push(item.chip.label);
  if (item.progress) bits.push(item.progress.label ?? `${percent(item.progress.value)}%`);
  return bits.join(', ');
}

/** A trend line for a w x h box, with the area under it: { line, area } as SVG path data ('' for under two values). */
export function sparkPath(values, w = 84, h = 26) {
  const vs = (values ?? []).map(Number).filter(Number.isFinite);
  if (vs.length < 2) return { line: '', area: '' };
  const lo = Math.min(...vs);
  const hi = Math.max(...vs);
  const span = hi - lo || 1;
  const pts = vs.map((v, i) => [(i / (vs.length - 1)) * w, h - 2 - ((v - lo) / span) * (h - 4)]);
  const line = pts.map(([x, y], i) => `${i ? 'L' : 'M'}${x.toFixed(1)},${y.toFixed(1)}`).join('');
  return { line, area: `${line}L${w},${h}L0,${h}Z` };
}
