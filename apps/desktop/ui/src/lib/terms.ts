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

/** Whether the person has accepted the current terms on this computer. */
export function termsAccepted(): boolean {
  try {
    return localStorage.getItem(KEY) === TERMS_VERSION;
  } catch {
    return false;
  }
}

export function acceptTerms(): void {
  try {
    localStorage.setItem(KEY, TERMS_VERSION);
  } catch {
    // Storage can be blocked; the person is asked again next time.
  }
}
