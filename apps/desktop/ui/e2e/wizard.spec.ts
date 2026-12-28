import { test, expect } from '@playwright/test';
import { openApp, expectUsable, calls } from './usability';

test.describe('setup wizard, fresh install (terms not accepted)', () => {
  test('the terms are on screen, the locked steps say why, and nothing is silently dead', async ({ page }, info) => {
    const errors = await openApp(page, '/welcome', 'fresh');
    await expect(page.getByRole('heading', { name: 'Review the license terms' })).toBeVisible();
    // The bug this guards against: the terms scrolled out of view while the rest was locked.
    await expect(page.getByLabel('I have read and accept the license terms')).toBeInViewport();
    await expect(page.getByRole('button', { name: 'Accept and continue' })).toBeInViewport();
    await expect(page.getByRole('status').filter({ hasText: 'unlock once you accept' })).toBeVisible();
    // Accept is disabled but says what to do.
    const accept = page.getByRole('button', { name: 'Accept and continue' });
    await expect(accept).toBeDisabled();
    await expect(accept).toHaveAttribute('title', /Tick the box/);
    await expectUsable(page, errors, 'wizard / fresh', info);
  });

  test('every locked step carries the reason it is locked', async ({ page }) => {
    await openApp(page, '/welcome', 'fresh');
    const locked = page.locator('li.step[inert]');
    expect(await locked.count()).toBeGreaterThanOrEqual(5);
    for (const li of await locked.all()) await expect(li).toHaveAttribute('data-reason', /Accept the license terms/);
  });

  test('accepting unlocks every step and starts the install', async ({ page }, info) => {
    const errors = await openApp(page, '/welcome', 'fresh');
    await page.getByLabel('I have read and accept the license terms').check();
    const accept = page.getByRole('button', { name: 'Accept and continue' });
    await expect(accept).toBeEnabled();
    await accept.click();
    await expect(page.locator('li.step[inert]')).toHaveCount(0);
    await expect(page.getByText('unlock once you accept')).toHaveCount(0);
    await expect.poll(async () => (await calls(page)).some((c) => c.cmd === 'start_model_download')).toBe(true);
    await expect(page.getByText('Installing additional components in the background')).toBeVisible();
    // The accepted terms are remembered on this computer.
    expect(await page.evaluate(() => localStorage.getItem('ceevee.termsAccepted'))).toBeTruthy();
    // After accepting, all five numbered steps are reachable.
    await expectUsable(page, errors, 'wizard / terms accepted', info);
  });

  test('the model name is never shown to the person', async ({ page }) => {
    await openApp(page, '/welcome', 'fresh');
    await page.getByLabel('I have read and accept the license terms').check();
    await page.getByRole('button', { name: 'Accept and continue' }).click();
    const text = await page.locator('main').innerText();
    expect(text).not.toMatch(/gguf|qwen|llama|gemma|phi-?\d/i);
  });

  test('any other page sends a fresh install to the wizard', async ({ page }) => {
    for (const path of ['/jobs', '/applications', '/profile', '/']) {
      await openApp(page, path, 'fresh');
      await expect(page).toHaveURL(/\/welcome$/);
    }
  });
});

test.describe('setup wizard, components already installed by another Turtlebox app', () => {
  test('terms still come first, and accepting does not download again', async ({ page }, info) => {
    const errors = await openApp(page, '/welcome', 'componentsPresent', {}, { 'ceevee.termsAccepted': '' });
    await expect(page.getByRole('button', { name: 'Accept and continue' })).toBeInViewport();
    await page.getByLabel('I have read and accept the license terms').check();
    await page.getByRole('button', { name: 'Accept and continue' }).click();
    await expect(page.locator('li.step[inert]')).toHaveCount(0);
    await expect(page.getByText('The additional components are installed.')).toBeVisible();
    expect((await calls(page)).some((c) => c.cmd === 'start_model_download')).toBe(false);
    await expectUsable(page, errors, 'wizard / components present', info);
  });
});

test.describe('setup wizard, terms accepted', () => {
  test('signed out: every step is open and clickable', async ({ page }, info) => {
    const errors = await openApp(page, '/welcome', 'componentsPresent');
    await expect(page.locator('li.step[inert]')).toHaveCount(0);
    await expect(page.getByRole('link', { name: 'Add a job type' })).toBeVisible();
    await expectUsable(page, errors, 'wizard / signed out', info);
  });

  test('found jobs: Keep all is clickable, keeps the rest and shows the result', async ({ page }, info) => {
    const found = (id: number, company: string, title: string) => ({ application_id: id, company, title, location: null, status: 'sent', message_id: null, subject: null, from: null, received_at: null, summary: null });
    const errors = await openApp(page, '/welcome', 'signedIn', {
      list_mail_accounts: [{ id: 1, provider: 'gmail', address: 'person@example.com', last_synced_at: '2026-12-14T09:00:00Z' }],
      list_found_jobs: [found(1, 'OpenRouter', 'Director'), found(2, 'GitLab', 'Staff PM'), found(3, 'Meta', 'PM')],
      confirm_all_found_jobs: 2,
    });
    await expect(page.getByText('found 3 jobs at 3 companies')).toBeVisible();
    await expectUsable(page, errors, 'wizard / found jobs', info);
    // Mark one Not mine first; Keep all then counts only what is left.
    await page.getByRole('button', { name: 'Not mine' }).first().click();
    await expect(page.getByRole('button', { name: 'Keep all 2' })).toBeVisible();
    await page.getByRole('button', { name: 'Keep all 2' }).click();
    await expect(page.getByText(/Kept 2 jobs\./)).toBeVisible();
    await expect(page.getByRole('button', { name: 'Not mine' })).toHaveCount(0);
    expect((await calls(page)).some((c) => c.cmd === 'confirm_all_found_jobs')).toBe(true);
  });

  test('the browser extension is a step: install from the store, or do it later', async ({ page }) => {
    await openApp(page, '/welcome', 'signedIn');
    const step = page.locator('#step-extension');
    await expect(step.getByRole('heading', { name: 'Add the browser extension' })).toBeVisible();
    await step.getByRole('button', { name: 'Install from the Chrome Web Store' }).click();
    expect((await calls(page)).some((c) => c.cmd === 'extension_open_store')).toBe(true);
    await step.getByRole('button', { name: 'Do it later' }).click();
    await expect(step.getByText('Left for later.')).toBeVisible();
    await expect(page.getByTestId('left-for-later')).toContainText('Add the browser extension');
  });

  test('signed in with a job type and resume: the person can leave to chat', async ({ page }) => {
    await openApp(page, '/welcome', 'signedIn');
    await expect(page.getByRole('link', { name: /Skip for now|Start in chat/ })).toBeVisible();
  });
});

test.describe('after an app update', () => {
  test('terms already accepted are not asked again when the webview storage was emptied', async ({ page }) => {
    await openApp(page, '/', 'licensed', {}, { 'ceevee.termsAccepted': '' });
    await expect(page.getByRole('navigation', { name: 'Sections' })).toBeVisible();
    await expect(page).not.toHaveURL(/welcome/);
    const cmds = (await calls(page)).map((c) => c.cmd);
    expect(cmds).toContain('terms_accepted_version');
  });
});
