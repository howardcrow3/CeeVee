import type { ThemeChoice } from './theme';

export type AccountHeader = { initial: string; name: string; email: string };

/**
 * The one header row at the top of the account menu. The name comes from the profile, the email from
 * the signed-in Google account first and the profile after that. Either can be missing.
 */
export function accountHeader(profileName: string, profileEmail: string, googleAddress: string | undefined): AccountHeader {
  const name = profileName.trim();
  const email = (googleAddress ?? '').trim() || profileEmail.trim();
  const seed = name || email;
  return { initial: seed ? seed.charAt(0).toUpperCase() : 'C', name: name || 'Your account', email };
}

/** The three theme buttons: icon-only, so each needs a name for screen readers and tooltips. */
export const themeChoices: { value: ThemeChoice; label: string }[] = [
  { value: 'system', label: 'Match system' },
  { value: 'light', label: 'Light' },
  { value: 'dark', label: 'Dark' }
];
