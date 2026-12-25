// Svelte 5 autosave (docs/DATA-ENTRY.md). The same timing as js/tb-autosave.js, with `state` and
// `error` as reactive state for a sheet's save tag. Copy this file next to tb-autosave.js.
import { Autosave as Core, AUTOSAVE_DELAY, saveStateText } from './tb-autosave.js';

export { AUTOSAVE_DELAY, saveStateText };

export class Autosave {
  /** @type {import('./tb-autosave.js').SaveState} */
  state = $state('idle');
  error = $state('');
  #core;

  /**
   * @param {() => Promise<void | boolean>} save
   * @param {{ delay?: number, draft?: boolean }} [opts]
   */
  constructor(save, opts = {}) {
    this.#core = new Core(save, {
      ...opts,
      onchange: (s, e) => {
        this.state = s;
        this.error = e;
      },
    });
  }

  /** @param {boolean} [now] */
  schedule(now = false) { this.#core.schedule(now); }
  flush() { return this.#core.flush(); }
  draft() { this.#core.draft(); }
  get pending() { return this.#core.pending; }
}
