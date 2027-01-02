import { test, expect, type Page } from '@playwright/test';
import { expectUsable, openApp } from './usability';

// "Review in CeeVee" in the browser extension opens Jobs on the jobs that were just sent.
const showJobs = (page: Page, ids: number[]) =>
  page.evaluate((ids) => (window as unknown as { __emit: (e: string, p: unknown) => void }).__emit('show-jobs', ids), ids);

for (const from of ['/', '/jobs']) {
  test(`jobs sent from the browser are shown alone and ticked, coming from ${from}`, async ({ page }, info) => {
    const errors = await openApp(page, from, 'signedIn');
    await showJobs(page, [2]);
    const strip = page.getByRole('region', { name: 'Jobs from your browser' });
    await expect(strip).toContainText('1 job from your browser');
    const table = page.getByRole('grid', { name: 'Jobs' });
    await expect(table.getByText('Design Lead')).toBeVisible();
    await expect(table.getByText('Senior Product Designer')).toHaveCount(0);
    await expect(page.getByRole('button', { name: 'Start application', exact: true })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Add to batch', exact: true })).toBeVisible();
    await expectUsable(page, errors, 'jobs from the browser', info);
    await page.screenshot({ path: test.info().outputPath('jobs.png') });
    await strip.getByRole('button', { name: 'Show all jobs' }).click();
    await expect(strip).toHaveCount(0);
    await expect(table.getByText('Senior Product Designer')).toBeVisible();
    // Asking again for the same jobs works too.
    await showJobs(page, [2]);
    await expect(strip).toBeVisible();
    await expect(table.getByText('Senior Product Designer')).toHaveCount(0);
  });
}

test('sent jobs that are no longer in the list say why', async ({ page }) => {
  await openApp(page, '/jobs', 'signedIn');
  await showJobs(page, [99]);
  await expect(page.getByRole('region', { name: 'Jobs from your browser' })).toContainText('You have applied to them or deleted them.');
});
