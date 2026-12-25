/**
 * Turtlebox autosave (docs/DATA-ENTRY.md, "Autosave"). Framework-free, so every app shares the same
 * timing: typing saves about 0.6 s after the last change, choices save at once, saves never overlap,
 * and closing flushes whatever is waiting.
 *
 *   const a = new Autosave(save, { onchange: (state, error) => render(state, error) });
 *   input.oninput = () => a.schedule();     // typing
 *   select.onchange = () => a.schedule(true); // a choice: save now
 *   sheet.onclose = () => a.flush();
 *
 * `save` returns a promise. Resolving to false means "nothing could be saved yet" (a new item whose
 * required fields aren't valid), so the state stays "draft". Throwing sets "error" with the message.
 * Svelte apps use svelte/tb-autosave.svelte.js, which wraps this class with reactive state.
 */
export const AUTOSAVE_DELAY = 600;

/** The words for each state, for the tag beside a sheet's title. Empty means show nothing. */
export function saveStateText(state) {
  switch (state) {
    case 'draft': return 'Draft';
    case 'saving': return 'Saving…';
    case 'saved': return '✓ Saved';
    case 'error': return 'Not saved';
    default: return '';
  }
}

export class Autosave {
  #save;
  #delay;
  #onchange;
  #timer;
  #running = null;
  #again = false;
  #state = 'idle';
  #error = '';

  constructor(save, opts = {}) {
    this.#save = save;
    this.#delay = opts.delay ?? AUTOSAVE_DELAY;
    this.#onchange = opts.onchange;
    if (opts.draft) this.#set('draft', '');
  }

  get state() { return this.#state; }
  get error() { return this.#error; }

  #set(state, error) {
    this.#state = state;
    this.#error = error;
    this.#onchange?.(state, error);
  }

  /** Something changed: save after the delay (or at once, with `now`). */
  schedule(now = false) {
    clearTimeout(this.#timer);
    this.#timer = undefined;
    if (now) void this.flush();
    else this.#timer = setTimeout(() => void this.flush(), this.#delay);
  }

  /** Save whatever is waiting now, after any save already running. */
  async flush() {
    clearTimeout(this.#timer);
    this.#timer = undefined;
    if (this.#running) {
      this.#again = true;
      return this.#running;
    }
    this.#running = (async () => {
      do {
        this.#again = false;
        this.#set('saving', this.#error);
        try {
          const done = await this.#save();
          this.#set(done === false ? 'draft' : 'saved', '');
        } catch (e) {
          this.#set('error', e instanceof Error ? e.message : String(e));
        }
      } while (this.#again);
    })();
    try {
      await this.#running;
    } finally {
      this.#running = null;
    }
  }

  /** Back to draft (a new item that isn't valid yet), dropping anything waiting. */
  draft() {
    clearTimeout(this.#timer);
    this.#timer = undefined;
    this.#set('draft', '');
  }

  /** True while a save is waiting or running. */
  get pending() {
    return this.#timer !== undefined || this.#running !== null;
  }
}
