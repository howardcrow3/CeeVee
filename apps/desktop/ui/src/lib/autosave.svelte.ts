// One way to save a form without a Save button: wait a moment after the last change, save, and show
// the state in <SaveStatus>. A failed save keeps the change and offers a retry; it never retries on
// its own, so a form that cannot be saved does not loop.

export type SaveState = 'idle' | 'pending' | 'saving' | 'saved' | 'error';

export const AUTOSAVE_DELAY_MS = 800;

export class Autosave {
  state = $state<SaveState>('idle');
  error = $state('');
  #timer: ReturnType<typeof setTimeout> | null = null;
  #running: Promise<void> | null = null;
  #again = false;
  readonly #delay: number;
  readonly #save: () => Promise<string | null>;

  /** `save` returns an error message, or null when it worked. It is called with the form's latest values each time. */
  constructor(save: () => Promise<string | null>, delay = AUTOSAVE_DELAY_MS) {
    this.#save = save;
    this.#delay = delay;
  }

  /** Something changed: save after the person pauses. */
  touch() {
    if (this.#timer) clearTimeout(this.#timer);
    if (this.state !== 'saving') this.state = 'pending';
    this.#timer = setTimeout(() => void this.flush(), this.#delay);
  }

  /** Save now, for example when leaving the page. Waits for a save already under way. */
  async flush(): Promise<void> {
    if (this.#timer) {
      clearTimeout(this.#timer);
      this.#timer = null;
    }
    if (this.#running) {
      this.#again = true;
      return this.#running;
    }
    this.#running = this.#run();
    try {
      await this.#running;
    } finally {
      this.#running = null;
    }
    if (this.#again) {
      this.#again = false;
      await this.flush();
    }
  }

  async #run() {
    this.state = 'saving';
    this.error = '';
    let err: string | null;
    try {
      err = await this.#save();
    } catch (e) {
      err = String(e);
    }
    if (err) {
      this.error = err;
      this.state = 'error';
    } else {
      this.state = this.#timer ? 'pending' : 'saved';
    }
  }

  retry() {
    return this.flush();
  }

  /** Forget the status, for example after loading different data. */
  reset() {
    if (this.#timer) clearTimeout(this.#timer);
    this.#timer = null;
    this.state = 'idle';
    this.error = '';
  }
}
