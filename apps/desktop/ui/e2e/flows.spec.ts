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
  await expect(page.getByRole('menu', { name: 'Account' }).getByRole('button', { name: 'Buy', exact: true })).toBeVisible();
});

test('profile: no Save button; typing saves itself and says so', async ({ page }, info) => {
  const errors = await openApp(page, '/profile', 'signedIn', { save_profile_view: null });
  await expect(page.getByRole('button', { name: /save profile/i })).toHaveCount(0);
  await page.getByRole('textbox', { name: 'Headline' }).fill('Lead product designer');
  await expect(page.locator('[data-state=saved]')).toBeVisible();
  const saves = (await calls(page)).filter((c) => c.cmd === 'save_profile_view');
  expect(saves.length).toBeGreaterThan(0);
  expect(JSON.stringify(saves.at(-1)!.args)).toContain('Lead product designer');
  await expectUsable(page, errors, 'profile / autosaved', info);
});

test('profile: job dates are a month and year picker, no day', async ({ page }) => {
  await openApp(page, '/profile', 'signedIn', { save_profile_view: null });
  await page.getByRole('button', { name: 'Add a job by hand' }).click();
  await page.getByRole('combobox', { name: 'Started, year' }).selectOption('2021');
  await page.getByRole('combobox', { name: 'Started, month' }).selectOption('03');
  await expect(page.locator('[data-state=saved]')).toBeVisible();
  const last = (await calls(page)).filter((c) => c.cmd === 'save_profile_view').at(-1)!;
  expect(JSON.stringify(last.args)).toContain('"start_date":"2021-03"');
});
