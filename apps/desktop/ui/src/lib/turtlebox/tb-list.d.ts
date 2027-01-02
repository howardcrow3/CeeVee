// Types for js/tb-list.js (docs/LIST.md).

export type Key = string | number;
export type SortDir = 'asc' | 'desc';
export interface Sort { by: string; dir: SortDir }
export type Density = 'compact' | 'comfortable';

export interface EditSpec {
  /** 'text' is a quiet text box, 'select' a menu of options, 'combo' a text box with suggestions. */
  kind: 'text' | 'select' | 'combo';
  options?: (string | { value: string; label: string })[];
  placeholder?: string;
}

export interface Column<T = unknown> {
  id: string;
  label: string;
  /** The raw value, for sort and search. Defaults to row[id]. */
  value?(row: T): unknown;
  /** What the cell shows. Defaults to the value as text. */
  format?(value: never, row: T): string;
  /** Text searched for this column. Defaults to the shown text. */
  search?(row: T): string;
  compare?(a: never, b: never): number;
  kind?: 'text' | 'number' | 'date';
  align?: 'left' | 'right' | 'center';
  sortable?: boolean;
  sortFirst?: SortDir;
  searchable?: boolean;
  /** A CSS length for the column, such as '96px' or '20%'. */
  width?: string;
  /** Keep the text on one line and cut it with an ellipsis. Default true. */
  nowrap?: boolean;
  /** Hidden columns still search and sort. */
  hidden?: boolean;
  edit?: EditSpec;
  /** Svelte only: a snippet that draws the cell. */
  cell?: unknown;
  /** Plain DOM only: draws the cell into td. */
  render?(td: HTMLTableCellElement, row: T): void;
}

export const VIRTUAL_THRESHOLD: number;
export const ROW_HEIGHT: Record<Density, number>;

export function columnValue<T>(column: Column<T>, row: T): unknown;
export function cellText<T>(column: Column<T>, row: T): string;
export function compareValues(a: unknown, b: unknown): number;
export function sortRows<T>(rows: readonly T[], columns: readonly Column<T>[], sort: Sort | null | undefined): T[];
export function nextSort(sort: Sort | null | undefined, column: Column): Sort | null;
export function ariaSort(sort: Sort | null | undefined, column: Column): 'none' | 'ascending' | 'descending';

export interface Term { text: string; exclude: boolean; field: string | null }
export function parseQuery(query: string): Term[];
export function matchRow<T>(row: T, columns: readonly Column<T>[], terms: Term[]): boolean;
export function filterRows<T>(rows: readonly T[], columns: readonly Column<T>[], query: string): T[];
export function viewRows<T>(rows: readonly T[], columns: readonly Column<T>[], opts?: { query?: string; sort?: Sort | null }): T[];

export function toggleKey(selected: ReadonlySet<Key>, key: Key, on?: boolean): Set<Key>;
export function selectRange(selected: ReadonlySet<Key>, keys: readonly Key[], anchor: Key | null, key: Key): Set<Key>;
export function toggleAll(selected: ReadonlySet<Key>, keys: readonly Key[], on: boolean): Set<Key>;
export function selectionState(selected: ReadonlySet<Key>, keys: readonly Key[]): 'none' | 'some' | 'all';
export function pruneSelection<S extends ReadonlySet<Key>>(selected: S, keys: readonly Key[]): S | Set<Key>;

export type ListAction =
  | { type: 'move'; to: 'next' | 'prev' | 'first' | 'last' | 'pagedown' | 'pageup'; extend: boolean }
  | { type: 'toggle' } | { type: 'open' } | { type: 'all' } | { type: 'clear' } | { type: 'edit' };
export function isEditable(target: unknown): boolean;
export function keyAction(
  e: { key: string; shiftKey?: boolean; metaKey?: boolean; ctrlKey?: boolean; altKey?: boolean; target?: unknown },
  opts?: { selectable?: boolean; editable?: boolean },
): ListAction | null;
export function moveIndex(index: number, count: number, to: string, page?: number): number;

export function windowRange(o: { count: number; rowHeight: number; scrollTop?: number; viewport?: number; overscan?: number }): { start: number; end: number; top: number; bottom: number };
export function scrollToIndex(o: { index: number; rowHeight: number; scrollTop: number; viewport: number; offset?: number }): number | null;

export type ListState = 'loading' | 'error' | 'empty' | 'nomatch' | 'ready';
export function listState(o: { loading?: boolean; error?: string; total?: number; shown?: number }): ListState;
export function plural(n: number, noun?: string | { one: string; many: string }): string;
export function countText(shown: number, total: number, noun?: string | { one: string; many: string }): string;
export function selectedText(selected: ReadonlySet<Key>, shownKeys: readonly Key[]): string;

export interface Group<T = unknown> {
  /** The group a row belongs to, such as its day. Rows in a run with the same key share a header. */
  by(row: T): string;
  /** Header text for a group; defaults to the key. */
  label?(key: string, rows: T[]): string;
  /** Right-hand text on the header, such as the group's total. */
  total?(key: string, rows: T[]): string;
  /** Column id to line the total up under, such as the amount column; without it the total sits at the right edge. */
  totalColumn?: string;
  /** Column ids the groups follow when sorted by them; sorting by any other column shows a flat list. */
  sortBy?: string | string[];
}
export function groupActive<T>(group: Group<T> | null | undefined, sort: Sort | null | undefined): boolean;
export function groupRuns<T>(rows: readonly T[], by: (row: T) => string): { key: string; start: number; rows: T[] }[];
