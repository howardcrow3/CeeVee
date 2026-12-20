import { test, expect } from '@playwright/test';
import { openApp } from './usability';

// The "Needs you" chips on Applications are buttons: pressing one narrows the board to those jobs, and the
// review card for a job found in email keeps its three buttons on one line each.
test.use({ viewport: { width: 1280, height: 800 } });
const app = (id: number, title: string, review: string) => ({
  id, title, company: 'Acme Robotics', url: null, status: 'interview', applied_at: null, interview_at: '', deadline: '', follow_up_on: '',
  excitement: 0, origin: 'email', review, last_activity: '2026-12-12T10:00:00Z'
});
test('Needs you chips filter the board and the review card stays tidy', async ({ page }) => {
  await openApp(page, '/applications', 'signedIn', { list_applications: [app(1, 'Product Manager', 'pending'), app(2, 'Designer', 'confirmed')] });
  const chip = page.getByRole('button', { name: /found in your email, to check/ });
  await expect(chip).toBeVisible();
  await expect(page.getByRole('button', { name: 'Details of Designer' })).toBeVisible();
  await chip.click();
  await expect(chip).toHaveAttribute('aria-pressed', 'true');
  await expect(page.getByRole('button', { name: 'Details of Designer' })).toHaveCount(0);
  for (const name of ['Looks right', 'Fix', 'Not a job']) {
    const box = await page.getByRole('button', { name, exact: true }).first().boundingBox();
    expect(box!.height).toBeLessThan(40);
  }
  await page.getByRole('button', { name: 'Show all' }).click();
  await expect(page.getByRole('button', { name: 'Details of Designer' })).toBeVisible();
});
