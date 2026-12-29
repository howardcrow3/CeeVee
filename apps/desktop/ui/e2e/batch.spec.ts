import { test, expect } from '@playwright/test';
import { calls, expectUsable, openApp } from './usability';
import { batchItems } from './fixtures';

// The batch page: only complete applications can be approved, answers are kept as they are typed, and one that may
// already have been sent offers no way to remove or resend it without saying it did not go through.
test('approves together only what is complete and has nothing to double-check', async ({ page }) => {
  await openApp(page, '/jobs/batch', 'signedIn');
  await page.getByRole('button', { name: 'Approve and send 1' }).click();
  await expect.poll(async () => (await calls(page)).find((c) => c.cmd === 'batch_approve')?.args).toEqual({ ids: [8] });
});

test('answers are kept as typed and the sheet is usable', async ({ page }, info) => {
  const errors = await openApp(page, '/jobs/batch', 'signedIn');
  await page.getByRole('button', { name: 'Read Design Lead at Globex' }).click();
  const sheet = page.getByTestId('batch-sheet');
  await expect(sheet.getByRole('button', { name: 'Approve and send' })).toBeDisabled();
  await expect(sheet.getByText('only you can agree to this')).toBeVisible();
  await expectUsable(page, errors, 'batch sheet', info, '[data-testid=batch-sheet]');
  await sheet.getByRole('checkbox', { name: 'I agree' }).check();
  await expect.poll(async () => (await calls(page)).find((c) => c.cmd === 'batch_answer')?.args).toEqual({ id: 2, question: 0, answer: 'yes' });
});

test('a question that takes several answers keeps all that are ticked', async ({ page }) => {
  await openApp(page, '/jobs/batch', 'signedIn');
  await page.getByRole('button', { name: 'Read Design Lead at Globex' }).click();
  const group = page.getByTestId('batch-sheet').getByRole('group', { name: 'Which languages do you speak?' });
  await expect(group.getByRole('checkbox', { name: 'French' })).toBeChecked();
  await group.getByRole('checkbox', { name: 'Dutch' }).check();
  await expect.poll(async () => (await calls(page)).find((c) => c.cmd === 'batch_answer')?.args).toEqual({ id: 2, question: 2, answer: 'Dutch\nFrench' });
});

test('a drafted answer shows what to double-check, and the letter can be read', async ({ page }) => {
  await openApp(page, '/jobs/batch', 'signedIn');
  await page.getByRole('button', { name: 'Read Product Designer at Acme' }).click();
  const sheet = page.getByTestId('batch-sheet');
  await expect(sheet.getByText('Not in your profile, so check it: ten years')).toBeVisible();
  await sheet.getByText('Cover letter: read it').click();
  await expect(sheet.getByText('Dear Acme,')).toBeVisible();
});

test('one that may have been sent is never removed or resent by accident', async ({ page }) => {
  await openApp(page, '/jobs/batch', 'signedIn', { batch_view: { items: batchItems.filter((i) => i.id === 4), paused: false, waiting: '', per_day: 10, company_days: 30 } });
  await expect(page.getByRole('button', { name: 'It went through' })).toBeVisible();
  await expect(page.getByRole('button', { name: 'It did not, start again' })).toBeVisible();
  await expect(page.getByRole('button', { name: /^Remove/ })).toHaveCount(0);
});

test('jobs are added to the batch from the Jobs list', async ({ page }) => {
  await openApp(page, '/jobs', 'signedIn');
  await page.getByRole('checkbox', { name: /Design Lead/ }).check();
  await page.getByRole('button', { name: 'Add to batch' }).click();
  await expect(page.getByText('Added 1 job to the batch.')).toBeVisible();
  await expect(page.getByRole('link', { name: 'See the batch' })).toBeVisible();
});

test('limits are kept as typed and sending can be paused', async ({ page }) => {
  await openApp(page, '/jobs/batch', 'signedIn');
  await page.getByLabel('Applications a day').fill('5');
  await expect.poll(async () => (await calls(page)).find((c) => c.cmd === 'batch_set_limits')?.args).toEqual({ perDay: 5, companyDays: 30 });
  await page.getByRole('button', { name: 'Pause sending' }).click();
  await expect.poll(async () => (await calls(page)).find((c) => c.cmd === 'batch_set_paused')?.args).toEqual({ paused: true });
});
