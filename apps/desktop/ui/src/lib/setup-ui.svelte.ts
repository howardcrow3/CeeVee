import { onboardingFinished, markOnboardingFinished, clearOnboardingFinished } from '$lib/onboarding';

const LATER = 'ceevee.setupLater';

function readLater(): string[] {
  try {
    const v = JSON.parse(localStorage.getItem(LATER) ?? '[]');
    return Array.isArray(v) ? v.filter((x) => typeof x === 'string') : [];
  } catch {
    return [];
  }
}

/** Setup is live until the person finishes or skips it. "Run setup again" makes it live again. */
export const setup = $state({ finished: onboardingFinished(), later: readLater() });

export function finishSetup() {
  setup.finished = true;
  markOnboardingFinished();
}

export function restartSetup() {
  setup.finished = false;
  setup.later = [];
  clearOnboardingFinished();
  try {
    localStorage.removeItem(LATER);
  } catch {
    // Storage can be blocked; setup still restarts for this visit.
  }
}

/** Answer a section "Do it later" (on), or take the answer back (off). */
export function setLater(key: string, on: boolean) {
  setup.later = on ? [...setup.later.filter((k) => k !== key), key] : setup.later.filter((k) => k !== key);
  try {
    localStorage.setItem(LATER, JSON.stringify(setup.later));
  } catch {
    // Storage can be blocked.
  }
}
