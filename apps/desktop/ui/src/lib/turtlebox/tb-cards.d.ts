// Types for js/tb-cards.js (docs/CARDS.md).

export type Key = string | number;
export type Tone = 'neutral' | 'accent' | 'ok' | 'warn' | 'danger' | 'info';
export type Noun = string | { one: string; many: string };

export interface CardProgress {
  /** 0 to 1; above 1 draws the part past the target as a second segment. */
  value: number;
  /** Words under or beside the bar, such as "62% of $20,000" or "Paid off in 14 months". */
  label?: string;
  /** Defaults to accent, or ok once the value reaches 1. */
  tone?: Tone;
}

export interface CardChip {
  label: string;
  tone?: Tone;
}

export interface CardItem {
  key: Key;
  title: string;
  /** A small badge right after the title, such as "Example" or "Joint". */
  badge?: string;
  /** Short facts under the title, joined by a dot: "Visa ending 4412", "22.99% APR". */
  details?: string[];
  /** Already formatted, such as "$12,400.00". */
  amount?: string;
  /** A second line under the amount: "of $20,000", "↑ $1,200 this year". */
  amountNote?: string;
  amountTone?: Tone;
  progress?: CardProgress;
  /** Status chip, shown first on the details line. */
  chip?: CardChip;
  /** Medallion picture URL (a logo); otherwise the `lead` snippet or initials. */
  image?: string | null;
  /** Medallion colour as a hue 0-359; defaults to one made from the title. */
  hue?: number;
  /** Small trend line values, drawn right of the details. */
  spark?: number[];
  /** Greys the card (closed, paused, hidden from the plan). */
  muted?: boolean;
}

export interface CardGroup<T extends CardItem = CardItem> {
  key: string;
  title: string;
  /** Dot colour before the title (CSS colour). */
  color?: string;
  /** Formatted group total for the header. */
  total?: string;
  /** Small note beside the title: "↑ $3,200 (4%) this year". */
  note?: string;
  noteTone?: Tone;
  /** A thin bar across the header (goal groups: saved of target). */
  progress?: CardProgress;
  items: T[];
  /** Draws the group as the one dark accent tile on the screen (use at most once). */
  inverse?: boolean;
  /** Shown as one quiet row when the group has no items. */
  emptyText?: string;
}

export const TONES: Tone[];
export function clamp01(v: unknown): number;
export function tone(t: unknown): Tone;
export function progressTone(p: CardProgress | null | undefined): Tone;
export function percent(v: unknown): number;
export function barSegments(v: unknown): { fill: number; over: number };
export function initials(name: string): string;
export function hue(name: string): number;
export function countText(n: number, noun?: Noun): string;
export function sum<T>(items: readonly T[], amount: (item: T) => unknown): number;
export function groupItems<T>(items: readonly T[], groupOf: (item: T) => unknown, order?: string[]): { key: string; items: T[] }[];
export function moveKey(keys: string[], key: string, by: number): string[];
export function moveBefore(keys: string[], key: string, target: string): string[];
export function toggleClosed(closed: string[], key: string): string[];
export function readState(storage: Storage | null | undefined, storageKey: string | undefined): { order: string[]; closed: string[] };
export function writeState(storage: Storage | null | undefined, storageKey: string | undefined, state: { order?: string[]; closed?: string[] }): void;
export function itemLabel(item: CardItem): string;
export function sparkPath(values: number[] | null | undefined, w?: number, h?: number): { line: string; area: string };
