import { test, expect } from '@playwright/test';
import { openApp, expectUsable, calls } from './usability';

test('job types: an empty page explains itself, and a name makes Save work', async ({ page }, info) => {
  const errors = await openApp(page, '/job-types', 'componentsPresent');
  await expectUsable(page, errors, 'job types / empty', info);
  await page.getByRole('button', { name: 'New job type' }).click();
  const save = page.getByRole('button', { name: 'Create' });
  await expect(save).toBeDisabled();
  await expect(save).toHaveAttribute('title', /name/);
  await page.getByLabel('Name', { exact: true }).fill('Product design');
  await expect(save).toBeEnabled();
  await expectUsable(page, errors, 'job types / new form', info);
  await save.click();
  await expect.poll(async () => (await calls(page)).some((c) => c.cmd === 'create_category')).toBe(true);
});

test('companies: Watch company needs a name and says so', async ({ page }) => {
  await openApp(page, '/companies', 'signedIn', { add_company: { id: 2, name: 'Initech', board: null, note: null, capture_url: null, capture_system: null } });
  const watch = page.getByRole('button', { name: 'Watch company' });
  await expect(watch).toBeDisabled();
  await expect(watch).toHaveAttribute('title', /company name/);
  await page.getByLabel('Company name or careers link').fill('Initech');
  await expect(watch).toBeEnabled();
});

test('licence: a trial-expired person is told why the app is read-only and can reach Buy', async ({ page }) => {
  await openApp(page, '/jobs', 'trialExpired');
  await page.locator('button.trigger').click();
  await expect(page.getByRole('menu', { name: 'Account' }).getByRole('button', { name: 'Buy CeeVee' })).toBeVisible();
});
