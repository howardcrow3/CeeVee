import { test, expect } from '@playwright/test';
import { openApp, expectUsable, calls } from './usability';

test('job types: an empty page explains itself, and a name makes Create work', async ({ page }, info) => {
  const errors = await openApp(page, '/job-types', 'componentsPresent');
  await expectUsable(page, errors, 'job types / empty', info);
  await page.getByRole('button', { name: 'New job type', exact: true }).click();
  const save = page.getByRole('button', { name: 'Create job type' });
  await expect(save).toBeDisabled();
  await expect(save).toHaveAttribute('title', /name/);
  await page.getByLabel('Name', { exact: true }).fill('Product design');
  await expect(save).toBeEnabled();
  await expectUsable(page, errors, 'job types / new form', info, '.tb-sheet');
  await save.click();
  await expect.poll(async () => (await calls(page)).some((c) => c.cmd === 'create_category')).toBe(true);
});

test('companies: Watch company needs a name and says so', async ({ page }) => {
  await openApp(page, '/companies', 'signedIn', { add_company: { id: 2, name: 'Initech', board: null, note: null, capture_url: null, capture_system: null } });
  const watch = page.getByRole('button', { name: 'Watch', exact: true });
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

test('profile: common application questions save themselves and can be left blank', async ({ page }) => {
  await openApp(page, '/profile', 'signedIn', { save_profile_view: null, save_profile_answers: [] });
  const q = page.getByRole('combobox', { name: 'Race' });
  await expect(q).toHaveValue('');
  await expect(q.locator('option', { hasText: 'Prefer not to answer' })).toHaveCount(1);
  await q.selectOption('Prefer not to answer');
  await expect.poll(async () => (await calls(page)).filter((c) => c.cmd === 'save_profile_answers').length).toBeGreaterThan(0);
  const last = (await calls(page)).filter((c) => c.cmd === 'save_profile_answers').at(-1)!;
  expect(JSON.stringify(last.args)).toContain('Prefer not to answer');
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

test('jobs: ticking jobs shows bulk actions; Delete asks first; Clear selection clears', async ({ page }, info) => {
  const errors = await openApp(page, '/jobs', 'signedIn', { dismiss_job: null, save_jobs: null, add_application: null });
  await page.getByRole('checkbox', { name: 'Select all shown' }).check();
  const bar = page.getByRole('region', { name: 'Selected jobs' });
  for (const name of ['Start application', 'Save', 'Mark applied', 'Watch company', 'Open postings', 'Export CSV', 'Delete selected', 'Clear selection']) {
    await expect(bar.getByRole('button', { name })).toBeVisible();
  }
  await expectUsable(page, errors, 'jobs / bulk bar', info);
  await bar.getByRole('button', { name: 'Save', exact: true }).click();
  await expect.poll(async () => (await calls(page)).some((c) => c.cmd === 'save_jobs')).toBe(true);
  await bar.getByRole('button', { name: 'Mark applied' }).click();
  await expect.poll(async () => (await calls(page)).filter((c) => c.cmd === 'add_application').length).toBe(2);
  // Applied jobs leave the list, so the selection is cleared; pick the rows again.
  await page.getByRole('checkbox', { name: 'Select all shown' }).check();
  await bar.getByRole('button', { name: 'Delete selected' }).click();
  const confirm = page.getByRole('alertdialog', { name: 'Confirm delete' });
  await expect(confirm).toBeVisible();
  await confirm.getByRole('button', { name: 'Keep them' }).click();
  await expect(confirm).toHaveCount(0);
  expect((await calls(page)).filter((c) => c.cmd === 'dismiss_job')).toHaveLength(0);
  await bar.getByRole('button', { name: 'Delete selected' }).click();
  await confirm.getByRole('button', { name: 'Yes, delete' }).click();
  await expect.poll(async () => (await calls(page)).filter((c) => c.cmd === 'dismiss_job').length).toBe(2);
});

test('jobs: each row has a … menu that closes on outside click and Escape', async ({ page }, info) => {
  const errors = await openApp(page, '/jobs', 'signedIn', { save_jobs: null });
  const more = page.getByRole('button', { name: 'More for Senior Product Designer' }).or(page.locator('summary[aria-label="More for Senior Product Designer"]'));
  await expectUsable(page, errors, 'jobs / rows with menus', info);
  await more.first().click();
  const menu = page.getByRole('menu').first();
  await expect(menu.getByRole('menuitem', { name: 'Start application' })).toBeVisible();
  await expect(menu.getByRole('menuitem', { name: 'Delete' })).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(menu).toBeHidden();
  await more.first().click();
  await page.getByLabel('Search Jobs').click();
  await expect(menu).toBeHidden();
  await more.first().click();
  await menu.getByRole('menuitem', { name: 'Save' }).click();
  await expect(menu).toBeHidden();
  await expect.poll(async () => (await calls(page)).some((c) => c.cmd === 'save_jobs')).toBe(true);
});

test('jobs: with no job type, suggestions from mail add a job type in one click', async ({ page }, info) => {
  const errors = await openApp(page, '/jobs', 'componentsPresent', {
    create_category: { id: 5, name: 'Product Manager', titles: ['product manager'], keywords: [], locations: [], remote_ok: true, avoid: [], min_pay: 0, remote_only: false, active: true }
  });
  await expect(page.getByRole('region', { name: 'Job types CeeVee suggests' })).toBeVisible();
  await expectUsable(page, errors, 'jobs / suggestions', info);
  await page.getByRole('button', { name: 'Add Product Manager as a job type' }).click();
  await expect.poll(async () => (await calls(page)).some((c) => c.cmd === 'create_category')).toBe(true);
});

test('jobs: a suggestion can be dismissed and stays gone', async ({ page }) => {
  await openApp(page, '/jobs', 'componentsPresent', {});
  await page.getByRole('button', { name: 'Dismiss Product Manager' }).click();
  await expect.poll(async () => (await calls(page)).some((c) => c.cmd === 'dismiss_job_type_suggestion')).toBe(true);
  await expect(page.getByRole('region', { name: 'Job types CeeVee suggests' })).toHaveCount(0);
});

test('jobs: opening a job far down a long list opens its side sheet in view', async ({ page }) => {
  const many = Array.from({ length: 80 }, (_, i) => ({
    id: i + 1, title: `Role number ${i + 1}`, company: 'OpenAI', location: 'Remote', state: 'new', score: 80, url: `https://example.com/jobs/${i + 1}`, known: 0,
    fit: 'strong', why: 'Matches.', source: 'Ashby job board', found: '2026-12-14T10:00:00Z', watching: false, applied: false
  }));
  await openApp(page, '/jobs', 'signedIn', { list_jobs: many });
  const row = page.locator('[data-key="70"]');
  await row.scrollIntoViewIfNeeded();
  await row.click();
  const detail = page.getByRole('dialog', { name: 'Role number 70' });
  await expect(detail).toBeVisible();
  await expect(detail).toBeInViewport({ ratio: 0.9 });
  await page.mouse.wheel(0, 600);
  await expect(detail).toBeInViewport({ ratio: 0.9 });
});

const manyJobs = Array.from({ length: 80 }, (_, i) => ({
  id: i + 1, title: `Role number ${i + 1}`, company: 'OpenAI', location: 'Remote', state: 'new', score: 80, url: `https://example.com/jobs/${i + 1}`, known: 0,
  fit: 'strong', why: 'Matches.', source: 'Ashby job board', found: '2026-12-14T10:00:00Z', watching: false, applied: false
}));

test('jobs: Start application far down the list says what happened, in view, with a next step', async ({ page }) => {
  await openApp(page, '/jobs', 'signedIn', {
    list_jobs: manyJobs,
    start_application: { notes: ['Saved a cover letter in Documents.', 'Saved a resume in Documents.'], prepared: null, prepare_error: 'No browser is ready to open the form.' }
  });
  const row = page.locator('[data-key="70"]');
  await row.scrollIntoViewIfNeeded();
  await row.locator('summary').click();
  await page.getByRole('menuitem', { name: 'Start application' }).click();
  const toast = page.locator('.toast');
  await expect(toast).toContainText('Started 1 application');
  await expect(toast).toContainText('Saved a cover letter in Documents.');
  await expect(toast).toContainText('The form was not opened: No browser is ready to open the form.');
  await expect(toast.getByRole('link', { name: 'See it in Applications' })).toBeVisible();
  await expect(toast).toBeInViewport({ ratio: 1 });
  await toast.getByRole('button', { name: 'Dismiss message' }).click();
  await expect(toast).toHaveCount(0);
});

test('jobs: a failed Start application tells you why', async ({ page }) => {
  await openApp(page, '/jobs', 'signedIn', { list_jobs: manyJobs, start_application: { __error: 'The local AI is not ready yet.' } });
  const row = page.locator('[data-key="70"]');
  await row.scrollIntoViewIfNeeded();
  await row.locator('summary').click();
  await page.getByRole('menuitem', { name: 'Start application' }).click();
  const toast = page.locator('.toast');
  await expect(toast).toContainText('No application was started.');
  await expect(toast).toContainText('The local AI is not ready yet.');
  await expect(toast).toBeInViewport({ ratio: 1 });
});

test.describe('browser extension reminders', () => {
  for (const path of ['/', '/jobs', '/applications']) {
    test(`${path} offers the extension, and opens its setup in Settings`, async ({ page }, info) => {
      const errors = await openApp(page, path, 'licensed');
      const banner = page.getByRole('region', { name: 'Browser extension' });
      await expect(banner).toBeVisible();
      await expectUsable(page, errors, `extension reminder ${path}`, info);
      await banner.getByRole('button', { name: 'Add the extension' }).click();
      await page.getByRole('button', { name: 'Install from the Chrome Web Store' }).click();
      expect((await calls(page)).some((c) => c.cmd === 'extension_open_store')).toBe(true);
    });
  }

  test('Dismiss closes it on every page; the job sheet still mentions it', async ({ page }) => {
    await openApp(page, '/', 'licensed');
    const banner = page.getByRole('region', { name: 'Browser extension' });
    await banner.getByRole('button', { name: 'Dismiss' }).click();
    await expect(banner).toHaveCount(0);
    await page.goto('/jobs?open=1');
    await expect(page.getByTestId('job-detail').getByRole('button', { name: 'Add the browser extension' })).toBeVisible();
    await expect(banner).toHaveCount(0);
  });

  test('nothing is shown once a browser is connected', async ({ page }) => {
    await openApp(page, '/jobs?open=1', 'licensed', { extension_status: { running: true, connected: 1, pending_id: '', pending_browser: '', last_seen_secs: null, store_url: 'https://example.com/store' } });
    await expect(page.getByTestId('job-detail')).toBeVisible();
    await expect(page.getByRole('region', { name: 'Browser extension' })).toHaveCount(0);
    await expect(page.getByRole('button', { name: 'Add the browser extension' })).toHaveCount(0);
  });
});
