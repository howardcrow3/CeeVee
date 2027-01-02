// Design 2.0 (turtlebox-ui docs/DATA-ENTRY.md): a modal is only for terms, cloud consent, the camera
// scan and the command palette. Anything else opens in a side sheet. CeeVee's modals, and why:
//  - SettingsModal: the tabbed Settings the framework puts behind the account menu.
//  - CloudConsent: asks before anything goes to the cloud.
//  - AnalyticsPanel: asks once whether to share usage numbers.
//  - DownloadsPanel: the framework's downloads popover (docs/DOWNLOADS.md).
import { describe, expect, it } from 'vitest';

const allowed = ['SettingsModal.svelte', 'CloudConsent.svelte', 'AnalyticsPanel.svelte', 'DownloadsPanel.svelte'];
const sources = import.meta.glob('/src/**/*.svelte', { query: '?raw', import: 'default', eager: true }) as Record<string, string>;

describe('dialogs', () => {
  it('only the allowed screens make their own dialog', () => {
    const bad = Object.entries(sources)
      .filter(([f]) => !f.includes('/turtlebox/') && !allowed.some((a) => f.endsWith('/' + a)))
      .filter(([, s]) => /role="dialog"|<dialog\b|showModal\(/.test(s))
      .map(([f]) => f);
    expect(bad).toEqual([]);
  });
});
