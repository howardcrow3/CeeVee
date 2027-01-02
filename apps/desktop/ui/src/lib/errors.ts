/**
 * Turns a raw error from the app into something a person can act on: one short sentence and, where
 * there is one, a way to fix it. The raw text is logged for support and never shown.
 */
export type Fix = 'retry' | 'settings' | 'reconnect' | 'install-browser';
export type PlainError = { text: string; fix?: Fix; fixLabel?: string; /** The help article about this problem. */ help?: string };

const RULES: { match: RegExp; text: string; fix: Fix; fixLabel: string; help?: string }[] = [
  { match: /ProcessSingleton|SingletonLock|already open somewhere/i, text: "CeeVee's browser window is already open somewhere else. Close it, then try again.", fix: 'retry', fixLabel: 'Try again', help: 'stopped-partway' },
  // Before the next rule, which would also match the word chrome.
  { match: /install google chrome or microsoft edge/i, text: 'CeeVee needs Google Chrome or Microsoft Edge to fill in applications.', fix: 'install-browser', fixLabel: 'Get Chrome', help: 'stopped-partway' },
  { match: /could not open its browser|chrome|chromium|msedge|devtools|browser:/i, text: 'CeeVee could not open its browser. Close any Chrome or Edge window CeeVee opened, then try again.', fix: 'retry', fixLabel: 'Try again', help: 'stopped-partway' },
  { match: /error sending request|dns|timed out|timeout|connection (refused|reset)|network|offline/i, text: 'CeeVee could not reach the internet. Check your connection, then try again.', fix: 'retry', fixLabel: 'Try again' },
  { match: /database is locked|sqlite|sqlx|database:/i, text: 'CeeVee could not read or save your data just now. Try again in a moment.', fix: 'retry', fixLabel: 'Try again' },
  { match: /token|unauthori[sz]ed|401|403|sign.?in/i, text: 'CeeVee needs you to sign in again.', fix: 'reconnect', fixLabel: 'Open Settings' }
];

/** Raw text is long, has code-like punctuation, or names files and internals. */
function looksRaw(e: string): boolean {
  return e.length > 160 || /[{}]|\bat \w+::|\/[A-Za-z0-9_.-]+\/[A-Za-z0-9_.-]+|\\\\|os error|stack|panick|errno|\bExit\b/.test(e);
}

export function plainError(raw: string, log: (msg: string) => void = (m) => globalThis.console.warn(m)): PlainError {
  const e = (raw ?? '').toString().trim();
  if (e) log(`CeeVee error: ${e}`);
  for (const r of RULES) if (r.match.test(e)) return { text: r.text, fix: r.fix, fixLabel: r.fixLabel, ...(r.help ? { help: r.help } : {}) };
  if (!e || looksRaw(e)) return { text: 'Something went wrong on our side. Try again, and if it keeps happening, send feedback from the account menu.', fix: 'retry', fixLabel: 'Try again' };
  // Short, already-plain messages ("Pick a job first.") pass through, minus the "invalid input:" prefix.
  return { text: e.replace(/^invalid input:\s*/i, ''), fix: 'retry', fixLabel: 'Try again' };
}
