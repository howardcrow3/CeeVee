import { test, expect } from '@playwright/test';
import { openApp, expectUsable, calls } from './usability';

const job = (index: number, company: string, title: string, status: string, over: Record<string, unknown> = {}) => ({
  index, row: index + 2, company, title, location: 'Remote - US', url: `https://example.com/${index}`, known: false, status,
  note: status === 'repaired' ? 'The old link is dead. Found "Director" on the company\'s job board.' : '', keep_url: status === 'expired' ? '' : `https://example.com/${index}`,
  selected: status !== 'expired' && status !== 'no_link', ...over
});

const columns = { header: 0, company: 0, title: 1, location: 2, url: null, description: 4, about_company: 3, pay: null };

const checked = {
  name: 'jobs.xlsx', headers: ['Company', 'Job Title', 'Location', 'CoDescription', 'JobDescription'], columns, columns_ok: true, skipped: 0, repeated: 0,
  jobs: [job(0, 'Acme', 'Director of Product', 'live'), job(1, 'Acme', 'VP of Product', 'repaired'), job(2, 'Globex', 'Product Lead', 'expired'), job(3, 'Initech', 'Head of Product', 'unchecked'), job(4, 'Hooli', 'Product Chief', 'live', { known: true, selected: false })],
  checked: true, running: false, done: 5, total: 5, summary: '5 jobs: 2 still posted, 1 found again on the company\'s board, 1 closed or gone, 1 that could not be checked. 1 already in CeeVee.'
};
const waiting = { ...checked, checked: false, running: true, done: 2, jobs: checked.jobs.map((j) => ({ ...j, status: 'waiting', selected: false, known: false })) };
const unsure = { ...checked, columns: { ...columns, company: null, title: null }, columns_ok: false, jobs: [], checked: false };
const companies = [
  { name: 'Acme', jobs: 2, about: 'Makes anvils for the cloud.', watched: false },
  { name: 'Hooli', jobs: 1, about: '', watched: true }
];

test('import: the empty page tells you what to do and has a way to choose a file', async ({ page }, info) => {
  const errors = await openApp(page, '/jobs/import', 'signedIn');
  await expect(page.getByRole('button', { name: 'Choose a file' })).toBeEnabled();
  await expectUsable(page, errors, 'import / empty', info);
});

test('import: a checked list can be reviewed, added and its companies watched', async ({ page }, info) => {
  const errors = await openApp(page, '/jobs/import', 'signedIn', {
    sheet_view: checked, sheet_companies: companies,
    sheet_add: { added: 3, existing: 0, blocked: 0, no_link: 0, message: 'Added 3 jobs.' },
    sheet_watch: [{ name: 'Acme', board: 'greenhouse', note: '' }]
  });
  await expect(page.getByRole('status').filter({ hasText: '5 jobs: 2 still posted' })).toBeVisible();
  await expectUsable(page, errors, 'import / checked list', info);
  // The live, repaired and unchecked jobs are ticked; the closed one and the one we already have are not.
  await expect(page.getByLabel('Add Director of Product at Acme')).toBeChecked();
  await expect(page.getByLabel('Add Product Lead at Globex')).not.toBeChecked();
  await expect(page.getByLabel('Add Product Chief at Hooli')).toBeDisabled();
  await expect(page.getByLabel('Add Product Chief at Hooli')).toHaveAttribute('title', 'Already in CeeVee');
  const add = page.getByRole('button', { name: 'Add 3 jobs' });
  await add.click();
  await expect.poll(async () => (await calls(page)).find((c) => c.cmd === 'sheet_add')?.args).toEqual({ chosen: [0, 1, 3] });
  await expect(page.getByRole('status').filter({ hasText: 'Added 3 jobs.' })).toBeVisible();
  // A closed job can be added anyway by ticking it.
  await page.getByLabel('Add Product Lead at Globex').check();
  await expect(page.getByRole('button', { name: 'Add 1 job' })).toBeEnabled();
  await page.getByRole('button', { name: 'Watch 1 company' }).click();
  await expect.poll(async () => (await calls(page)).find((c) => c.cmd === 'sheet_watch')?.args).toEqual({ names: ['Acme'] });
  await expect(page.getByRole('status').filter({ hasText: 'Watching 1 company' })).toBeVisible();
});

test('import: choosing a file reads it and starts the check', async ({ page }) => {
  await openApp(page, '/jobs/import', 'signedIn', { sheet_open: checked, sheet_view: null, sheet_companies: companies });
  await page.locator('input[type=file]').setInputFiles({ name: 'jobs.csv', mimeType: 'text/csv', buffer: Buffer.from('Company,Job Title\nAcme,PM\n') });
  await expect.poll(async () => (await calls(page)).some((c) => c.cmd === 'sheet_open')).toBe(true);
  await expect.poll(async () => (await calls(page)).some((c) => c.cmd === 'sheet_check')).toBe(true);
});

test('import: a file that is not a list is refused in words', async ({ page }) => {
  await openApp(page, '/jobs/import', 'signedIn');
  await page.locator('input[type=file]').setInputFiles({ name: 'resume.pdf', mimeType: 'application/pdf', buffer: Buffer.from('%PDF') });
  await expect(page.getByRole('alert')).toContainText('.xlsx and .csv');
  expect((await calls(page)).some((c) => c.cmd === 'sheet_open')).toBe(false);
});

test('import: while links are checked there is progress and a way to stop', async ({ page }, info) => {
  const errors = await openApp(page, '/jobs/import', 'signedIn', { sheet_view: waiting });
  await expect(page.getByRole('progressbar', { name: 'Checking links' })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Stop checking' })).toBeEnabled();
  await expect(page.getByRole('button', { name: 'Add jobs' })).toBeDisabled();
  await expect(page.getByRole('button', { name: 'Add jobs' })).toHaveAttribute('title', /Tick the jobs|Wait/);
  await expectUsable(page, errors, 'import / checking', info);
  await page.getByRole('button', { name: 'Stop checking' }).click();
  await expect.poll(async () => (await calls(page)).some((c) => c.cmd === 'sheet_cancel')).toBe(true);
});

test('import: when the columns are unclear you choose them', async ({ page }, info) => {
  const errors = await openApp(page, '/jobs/import', 'signedIn', { sheet_view: unsure });
  const use = page.getByRole('button', { name: 'Use these columns' });
  await expect(use).toBeDisabled();
  await expect(use).toHaveAttribute('title', /company and job title/);
  await expectUsable(page, errors, 'import / choose columns', info);
  await page.getByLabel('Company column').selectOption('0');
  await page.getByLabel('Job title column').selectOption('1');
  await expect(use).toBeEnabled();
  await use.click();
  await expect.poll(async () => (await calls(page)).find((c) => c.cmd === 'sheet_set_columns')?.args).toMatchObject({ columns: { company: 0, title: 1 } });
});
