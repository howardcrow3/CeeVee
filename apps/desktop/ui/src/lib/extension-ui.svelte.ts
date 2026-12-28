import { commands } from '$lib/bindings';

const DISMISSED = 'ceevee.extensionBannerDismissed';

function readDismissed(): boolean {
  try {
    return localStorage.getItem(DISMISSED) === '1';
  } catch {
    return false;
  }
}

/** Whether a browser is connected (null until known), and whether the reminder banner was closed. */
export const extensionUi = $state<{ connected: boolean | null; dismissed: boolean }>({ connected: null, dismissed: readDismissed() });

export async function loadExtension(): Promise<void> {
  try {
    const v = await commands.extensionStatus();
    // While the local connection is down nothing can be set up, so nothing is suggested.
    extensionUi.connected = v.running ? v.connected > 0 : null;
  } catch {
    // Running outside the desktop app: stay quiet.
  }
}

/** Close the banner on every page, for good. Settings and the job sheet still offer the extension. */
export function dismissExtensionBanner(): void {
  extensionUi.dismissed = true;
  try {
    localStorage.setItem(DISMISSED, '1');
  } catch {
    // Storage can be blocked; it stays closed for this visit.
  }
}
