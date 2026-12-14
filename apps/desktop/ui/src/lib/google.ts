/**
 * Google shows "Google hasn't verified this app" until its review of CeeVee's Gmail access finishes.
 * While that is true, the sign-in button shows a short, calm heads-up first.
 *
 * When Google verifies CeeVee, set GOOGLE_UNVERIFIED to false. That one change removes the
 * heads-up everywhere the sign-in is offered (setup, Account menu, Settings, Inbox).
 */
export const GOOGLE_UNVERIFIED = true;

export const UNVERIFIED_HEADS_UP = {
  title: 'Google will say it has not verified CeeVee yet',
  body: 'CeeVee is still waiting for Google to finish reviewing it, so Google shows a warning screen. It is safe to continue: CeeVee only asks to read your email, and you can remove its access any time in your Google account.',
  steps: 'On that screen, click "Advanced", then "Go to CeeVee (unsafe)".',
  short: 'Google may warn the app is not verified yet. It is safe: click "Advanced", then "Go to CeeVee (unsafe)".'
} as const;

/** The heads-up to show, or null once Google has verified CeeVee. */
export function unverifiedHeadsUp(flag: boolean = GOOGLE_UNVERIFIED) {
  return flag ? UNVERIFIED_HEADS_UP : null;
}
