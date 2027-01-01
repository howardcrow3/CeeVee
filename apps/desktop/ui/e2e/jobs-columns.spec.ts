import { test, expect } from '@playwright/test';
import { openApp } from './usability';

// The Jobs list scrolls through a virtual window of rows. With auto table layout the column widths followed
// whichever rows were on screen, so the whole format shifted while scrolling. The layout must stay fixed.
test.use({ viewport: { width: 1280, height: 800 } });
test('Jobs list keeps one fixed multi-column layout', async ({ page }) => {
  await openApp(page, '/jobs', 'signedIn');
  const table = page.getByRole('grid', { name: 'Jobs' });
  await expect(table).toBeVisible();
  expect(await table.evaluate((t) => getComputedStyle(t).tableLayout)).toBe('fixed');
  const heads = await table.locator('thead th').allInnerTexts();
  for (const h of ['Role', 'Company', 'Place', 'Status', 'Pay', 'Fit', 'Source']) expect(heads.join('|')).toContain(h);
  await expect(table.getByText('$150k-$190k +').first()).toBeVisible();
});
