/**
 * A stand-in for the Tauri backend, injected into the page before the app starts. It answers `invoke` calls
 * from a fixture table, so the real UI runs in a plain browser. Every call is recorded on `window.__calls`,
 * and a command with no fixture is recorded on `window.__unmocked` (the tests fail on those, so a new
 * command can't be added to a screen without a fixture).
 *
 * This file is serialised into the page, so it may not import anything.
 */
export type Fixtures = Record<string, unknown>;

export function installTauriMock(args: { fixtures: Fixtures; storage: Record<string, string> }): void {
  const w = window as unknown as Record<string, unknown>;
  for (const [k, v] of Object.entries(args.storage)) if (v === '') localStorage.removeItem(k); else if (!sessionStorage.getItem('__seeded')) localStorage.setItem(k, v);
  sessionStorage.setItem('__seeded', '1');
  const calls: { cmd: string; args: unknown }[] = [];
  const unmocked: string[] = [];
  w.__calls = calls;
  w.__unmocked = unmocked;
  const state: Record<string, unknown> = JSON.parse(JSON.stringify(args.fixtures));
  w.__state = state;
  let cb = 1;
  // Events: a test sends one to the page with `window.__emit(name, payload)`.
  const callbacks = new Map<number, (e: unknown) => void>();
  const listeners: { event: string; handler: number }[] = [];
  w.__emit = (event: string, payload: unknown) => {
    for (const l of listeners) if (l.event === event) callbacks.get(l.handler)?.({ event, id: 0, payload });
  };
  w.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener: () => {} };
  w.__TAURI_INTERNALS__ = {
    metadata: { currentWindow: { label: 'main' }, currentWebview: { windowLabel: 'main', label: 'main' } },
    convertFileSrc: (p: string) => p,
    transformCallback: (f: (e: unknown) => void) => {
      callbacks.set(cb, f);
      return cb++;
    },
    unregisterCallback: () => {},
    invoke: async (cmd: string, a: unknown) => {
      calls.push({ cmd, args: a });
      if (cmd === 'plugin:event|listen') listeners.push(a as { event: string; handler: number });
      if (cmd.startsWith('plugin:event|')) return cmd.endsWith('listen') ? cb++ : null;
      if (cmd.startsWith('plugin:')) return null;
      if (!(cmd in state)) {
        unmocked.push(cmd);
        throw 'No fixture for ' + cmd;
      }
      // A few commands change what later reads return, so flows can run end to end.
      const a2 = (a ?? {}) as Record<string, unknown>;
      if (cmd === 'set_ai_settings') (state.ai_settings as { settings: unknown }).settings = a2.settings;
      if (cmd === 'start_model_download') (state.model_progress as { running: boolean }).running = true;
      if (cmd === 'cancel_model_download') (state.model_progress as { running: boolean }).running = false;
      if (cmd === 'create_category') {
        const list = state.list_categories as unknown[];
        list.push({ id: list.length + 1, titles: [], keywords: [], locations: [], remote_ok: true, avoid: [], min_pay: 0, remote_only: false, active: true, ...(a2.category as object) });
      }
      const v = state[cmd];
      if (v && typeof v === 'object' && '__error' in (v as object)) throw (v as { __error: string }).__error;
      return JSON.parse(JSON.stringify(v));
    }
  };
}
