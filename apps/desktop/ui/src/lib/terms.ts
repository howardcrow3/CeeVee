import { commands } from '$lib/bindings';

/** Version of the terms people accept. Bump it when the terms change so everyone is asked again. */
export const TERMS_VERSION = '2026-11-15';
const KEY = 'ceevee.termsAccepted';

/** The main points of the terms, in plain words. The full text is one click away. */
export const termsPoints: { title: string; text: string }[] = [
  { title: 'What you get', text: 'A license to run CeeVee on up to 2 of your own computers, paid once. After the 14-day trial CeeVee is read-only until you activate a license.' },
  { title: 'Your data is yours', text: 'It lives on your computer. CeeVee does not receive or sell it.' },
  { title: 'You are in charge', text: 'You choose how much CeeVee may do without asking, and you are responsible for what is sent in your name.' },
  { title: 'AI can be wrong', text: 'Read drafts and suggestions before you rely on them. CeeVee is not career, legal or financial advice and cannot promise a job.' },
  { title: 'Fair use', text: 'Do not share your license key or work around the license check.' }
];

/** Whether the person has accepted the current terms on this computer (the quick, cached answer). */
export function termsAccepted(): boolean {
  try {
    return localStorage.getItem(KEY) === TERMS_VERSION;
  } catch {
    return false;
  }
}

function remember(): void {
  try {
    localStorage.setItem(KEY, TERMS_VERSION);
  } catch {
    // Storage can be blocked; the data folder still has the answer.
  }
}

/**
 * Accept the current terms. The answer is saved in the data folder, which keeps it across app
 * updates; the webview's storage is only a quick copy of it.
 */
export function acceptTerms(): void {
  remember();
  void commands.acceptTerms(TERMS_VERSION).catch(() => {});
}

/**
 * Settle the answer at start-up. The data folder is the source of truth: if it holds the current
 * version, the person is not asked again, even when the webview's storage was emptied by an update.
 * An answer given before the data folder kept it is copied there once.
 */
export async function syncTerms(): Promise<boolean> {
  try {
    const r = await commands.termsAcceptedVersion();
    if (r.status === 'ok') {
      if (r.data === TERMS_VERSION) {
        remember();
        return true;
      }
      if (termsAccepted()) {
        await commands.acceptTerms(TERMS_VERSION);
        return true;
      }
      return false;
    }
  } catch {
    // Running outside the desktop app; fall through to the local copy.
  }
  return termsAccepted();
}
