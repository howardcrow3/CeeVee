// Types for js/tb-autosave.js (docs/DATA-ENTRY.md, "Autosave").

export type SaveState = 'draft' | 'idle' | 'saving' | 'saved' | 'error';

export const AUTOSAVE_DELAY: number;

/** "Draft", "Saving…", "✓ Saved", "Not saved", or "" for idle. */
export function saveStateText(state: SaveState): string;

export interface AutosaveOptions {
  /** Milliseconds after the last change before saving. Default 600. */
  delay?: number;
  /** Start as a draft (a new item that isn't valid yet). */
  draft?: boolean;
  /** Called on every state change. */
  onchange?: (state: SaveState, error: string) => void;
}

export class Autosave {
  /** `save` may resolve to false: nothing could be saved yet, so a new item stays a draft. */
  constructor(save: () => Promise<void | boolean>, opts?: AutosaveOptions);
  readonly state: SaveState;
  readonly error: string;
  /** Something changed: save after the delay (or at once, with `now`). */
  schedule(now?: boolean): void;
  /** Save whatever is waiting now, after any save already running. */
  flush(): Promise<void>;
  /** Back to draft, dropping anything waiting. */
  draft(): void;
  /** True while a save is waiting or running. */
  readonly pending: boolean;
}
