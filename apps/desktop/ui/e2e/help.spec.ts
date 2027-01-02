import { test, expect } from '@playwright/test';
import { calls, expectUsable, openApp } from './usability';

test.use({ viewport: { width: 1280, height: 800 } });

test('Help opens at the page you are on, reads an article, searches, and gives chat its place back', async ({ page }, info) => {
  const errors = await openApp(page, '/documents', 'signedIn');
  const topbar = page.locator('.topbar');
  if (await topbar.getByRole('button', { name: 'Ask CeeVee' }).count()) await topbar.getByRole('button', { name: 'Ask CeeVee' }).click();
  await topbar.getByRole('button', { name: 'Help', exact: true }).click();
  const help = page.getByRole('complementary', { name: 'Help' });
  await expect(help.getByRole('heading', { name: 'About this page' })).toBeVisible();
  await expect(page.getByRole('complementary', { name: 'Chat' })).toHaveCount(0);
  await expectUsable(page, errors, 'help / list', info, 'aside[aria-label=Help]');

  await help.locator('.entry').first().click();
  await expect(help.getByRole('article')).toContainText('How your profile, resume and job copies fit together');
  await expectUsable(page, errors, 'help / article', info, 'aside[aria-label=Help]');
  // Nothing is cut off sideways in the narrow panel.
  expect(await help.evaluate((el) => el.scrollWidth - el.clientWidth)).toBeLessThanOrEqual(1);

  await help.getByRole('button', { name: 'All help' }).click();
  await help.getByLabel('Search help').fill('zzz');
  await expect(help.getByRole('status')).toContainText('Nothing matches');
  await help.getByLabel('Search help').fill('restore backup');
  await help.getByRole('button', { name: /^Back up and restore/ }).click();
  await help.getByRole('article').getByRole('button', { name: 'Activate your license' }).click();
  await expect(help.getByRole('article')).toContainText('Activate your license or move it');
  await help.getByRole('article').getByRole('button', { name: 'turtlebox.studio/ceevee/license' }).click();
  await expect.poll(async () => (await calls(page)).filter((c) => c.cmd === 'open_posting').length).toBe(1);

  await help.getByRole('button', { name: 'Close help' }).click();
  await expect(help).toHaveCount(0);
  await expect(page.getByRole('complementary', { name: 'Chat' })).toBeVisible();
});

test('Help in Settings opens the article for that tab', async ({ page }) => {
  await openApp(page, '/jobs', 'signedIn');
  await page.locator('button.trigger').click();
  await page.getByRole('menuitem').first().click();
  const dialog = page.getByRole('dialog', { name: 'Settings' });
  await dialog.getByRole('button', { name: 'Backups' }).click();
  await dialog.locator('header').getByRole('button', { name: 'Help' }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.getByRole('complementary', { name: 'Help' }).getByRole('article')).toContainText('Back up and restore');
});

test('chat offers the article that answers a question', async ({ page }, info) => {
  const errors = await openApp(page, '/jobs', 'signedIn');
  const ask = page.locator('.topbar').getByRole('button', { name: 'Ask CeeVee' });
  if (await ask.count()) await ask.click();
  await page.getByLabel('Message CeeVee').fill('How do I restore a backup?');
  await page.getByRole('button', { name: 'Send', exact: true }).click();
  const read = page.getByRole('button', { name: 'Read: Back up and restore' });
  await expect(read).toBeVisible();
  const asked = (await calls(page)).find((c) => c.cmd === 'ask_model');
  expect(JSON.stringify(asked?.args)).toContain("From CeeVee's help");
  await expectUsable(page, errors, 'chat / help link', info, 'aside[aria-label=Chat]');
  await read.click();
  await expect(page.getByRole('complementary', { name: 'Help' }).getByRole('article')).toContainText('Back up and restore');
});
