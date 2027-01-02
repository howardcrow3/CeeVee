import { test } from '@playwright/test';
import { openApp, expectUsable } from './usability';
import type { Persona } from './fixtures';

const routes = [
  ['Chat', '/'], ['Profile', '/profile'], ['Job types', '/job-types'], ['Companies', '/companies'], ['Jobs', '/jobs'], ['Import jobs', '/jobs/import'], ['Batch', '/jobs/batch'], ['Interview guide', '/applications/guide?id=2'],
  ['Applications', '/applications'], ['Inbox', '/inbox'], ['Network', '/network'], ['Documents', '/documents']
] as const;
const personas: Persona[] = ['componentsPresent', 'signedIn', 'licensed', 'trialExpired'];

for (const persona of personas) {
  for (const [name, path] of routes) {
    test(`${name} is usable (${persona})`, async ({ page }, info) => {
      const errors = await openApp(page, path, persona);
      await expectUsable(page, errors, `${name} / ${persona}`, info);
    });
  }
}
