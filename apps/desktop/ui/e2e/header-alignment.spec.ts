import { test, expect } from '@playwright/test';
import { openApp } from './usability';

/**
 * Every page header (the row holding the page title and its buttons) must line up:
 * all of its controls share one top edge and one height, on every page, in both themes.
 * A segmented control counts as one control. The Ask CeeVee / Hide chat button lives in the top bar above the row.
 */
const routes = ['/', '/profile', '/job-types', '/companies', '/jobs', '/applications', '/inbox', '/network', '/documents'];

for (const scheme of ['light', 'dark'] as const) {
  test.describe(`header alignment (${scheme})`, () => {
    test.use({ colorScheme: scheme, viewport: { width: 1280, height: 800 } });
    for (const path of routes) {
      test(`controls in the ${path} header share one top edge and height`, async ({ page }) => {
        await openApp(page, path, 'signedIn');
        const boxes = await page.evaluate(() => {
          const main = document.querySelector('main.content') as HTMLElement;
          // Controls in the first row of the page: everything whose top sits within the first 60px of the page body.
          const top0 = main.getBoundingClientRect().top;
          const sel = 'button, .button, .seg';
          const out: { name: string; top: number; height: number }[] = [];
          for (const el of main.querySelectorAll(sel)) {
            if (el.parentElement?.closest('.seg')) continue; // the group is measured, not its parts
            if (el.closest('[role=dialog], [role=menu], aside[aria-label=Chat]')) continue;
            const r = el.getBoundingClientRect();
            if (r.width === 0 || r.height === 0 || r.top - top0 > 40) continue;
            if (getComputedStyle(el).visibility === 'hidden') continue;
            out.push({ name: ((el as HTMLElement).innerText || el.getAttribute('aria-label') || '').trim().slice(0, 30), top: Math.round(r.top * 2) / 2, height: Math.round(r.height * 2) / 2 });
          }
          return out;
        });
        // Pages without header controls (nothing to line up) are fine; pages with controls must agree.
        if (boxes.length < 2) return;
        const describe = boxes.map((b) => `${b.name || '?'} top=${b.top} h=${b.height}`).join('; ');
        expect(new Set(boxes.map((b) => b.top)).size, `tops differ: ${describe}`).toBe(1);
        expect(new Set(boxes.map((b) => b.height)).size, `heights differ: ${describe}`).toBe(1);
      });
    }
  });
}

test.describe('Ask CeeVee button', () => {
  test.use({ viewport: { width: 1280, height: 800 } });
  for (const path of ['/jobs', '/job-types', '/companies']) {
    test(`${path}: matches the page buttons in height and right edge`, async ({ page }) => {
      await openApp(page, path, 'signedIn');
      const m = await page.evaluate(() => {
        const ask = document.querySelector('.chatbtn')!.getBoundingClientRect();
        const main = document.querySelector('main.content') as HTMLElement;
        const top0 = main.getBoundingClientRect().top;
        let right = 0, height = 0;
        for (const el of main.querySelectorAll('button, .button')) {
          if (el.closest('[role=dialog], [role=menu], aside[aria-label=Chat], .seg')) continue;
          const r = el.getBoundingClientRect();
          if (!r.width || r.top - top0 > 40 || r.right < right) continue;
          right = r.right; height = r.height;
        }
        return { askRight: ask.right, askHeight: ask.height, right, height };
      });
      if (!m.right) return;
      expect(Math.abs(m.askRight - m.right), JSON.stringify(m)).toBeLessThanOrEqual(1);
      expect(Math.abs(m.askHeight - m.height), JSON.stringify(m)).toBeLessThanOrEqual(1);
    });
  }
});
