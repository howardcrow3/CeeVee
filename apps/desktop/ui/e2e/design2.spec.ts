import { test, expect } from '@playwright/test';
import { openApp, expectUsable, calls } from './usability';

test('home: shows the four headline tiles and the chat opens as a side panel on any page', async ({ page }, info) => {
  const errors = await openApp(page, '/', 'signedIn');
  await expect(page.getByTestId('stat-tiles')).toBeVisible();
  await expectUsable(page, errors, 'home / tiles', info);
  await page.getByRole('link', { name: 'Jobs' }).click();
  await page.getByRole('button', { name: 'Ask CeeVee' }).click();
  await expect(page.getByRole('complementary', { name: 'Chat' })).toBeVisible();
  await page.getByRole('button', { name: 'Hide chat' }).click();
  await expect(page.getByRole('complementary', { name: 'Chat' })).toHaveCount(0);
});

test('jobs: typing in the blank row opens a new job in the side sheet, with no Add job button', async ({ page }, info) => {
  const errors = await openApp(page, '/jobs', 'signedIn');
  await expect(page.getByRole('button', { name: 'Add job', exact: true })).toHaveCount(0);
  await page.getByLabel('Add a job').fill('Senior Designer');
  await page.getByLabel('Add a job').press('Enter');
  const sheet = page.getByRole('dialog', { name: 'Senior Designer' });
  await expect(sheet).toBeVisible();
  await expectUsable(page, errors, 'jobs / new job sheet', info, '.tb-sheet');
  await page.keyboard.press('Escape');
  await expect(sheet).toHaveCount(0);
});

test('companies: the quick row watches a company on Enter', async ({ page }) => {
  await openApp(page, '/companies', 'signedIn', { add_company: { id: 2, name: 'Initech', board: null, note: null, capture_url: null, capture_system: null } });
  const box = page.getByLabel('Company name or careers link');
  await box.fill('Initech');
  await box.press('Enter');
  await expect.poll(async () => (await calls(page)).some((c) => c.cmd === 'add_company')).toBe(true);
});

test('applications: Add application opens a side sheet and the tiles show', async ({ page }, info) => {
  const errors = await openApp(page, '/applications', 'signedIn');
  await expect(page.getByTestId('stat-tiles')).toBeVisible();
  await page.getByRole('button', { name: 'Add application' }).click();
  await expect(page.getByTestId('application-add-sheet')).toBeVisible();
  await expectUsable(page, errors, 'applications / add sheet', info, '.tb-sheet');
});

test('job types: a card opens its side sheet and autosaves, with no Save button', async ({ page }, info) => {
  const errors = await openApp(page, '/job-types', 'signedIn');
  await page.getByRole('button', { name: /^Edit Product design/ }).click();
  const sheet = page.getByTestId('job-type-sheet');
  await expect(sheet).toBeVisible();
  await expect(sheet.getByRole('button', { name: /^Save/ })).toHaveCount(0);
  await expectUsable(page, errors, 'job types / edit sheet', info, '.tb-sheet');
});
