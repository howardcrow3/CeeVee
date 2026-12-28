import { test, expect, type Page } from '@playwright/test';
import { openApp, expectUsable, calls } from './usability';
import type { Persona } from './fixtures';

const personas: Persona[] = ['componentsPresent', 'signedIn', 'trialExpired'];

async function openAccountMenu(page: Page) {
  await page.locator('button.trigger').click();
  await expect(page.getByRole('menu', { name: 'Account' })).toBeVisible();
}

for (const persona of personas) {
  test.describe(`account menu and settings (${persona})`, () => {
    test('the account menu opens, is usable, and closes on Escape and on an outside click', async ({ page }, info) => {
      const errors = await openApp(page, '/jobs', persona);
      await openAccountMenu(page);
      await expectUsable(page, errors, `account menu / ${persona}`, info, '[role=menu]');
      await page.keyboard.press('Escape');
      await expect(page.getByRole('menu', { name: 'Account' })).toHaveCount(0);
      await openAccountMenu(page);
      await page.locator('main').click({ position: { x: 300, y: 300 } });
      await expect(page.getByRole('menu', { name: 'Account' })).toHaveCount(0);
    });

    test('every settings tab opens, is usable, and the dialog closes on Escape, Close and the backdrop', async ({ page }, info) => {
      const errors = await openApp(page, '/jobs', persona);
      await openAccountMenu(page);
      await page.getByRole('menuitem').first().click();
      const dialog = page.getByRole('dialog', { name: 'Settings' });
      await expect(dialog).toBeVisible();
      const tabs = dialog.getByRole('navigation', { name: 'Settings sections' }).getByRole('button');
      const n = await tabs.count();
      expect(n).toBeGreaterThan(3);
      for (let i = 0; i < n; i++) {
        const tab = tabs.nth(i);
        const label = (await tab.innerText()).trim();
        await tab.click();
        await expect(tab).toHaveAttribute('aria-current', 'page');
        await page.waitForTimeout(150);
        await expectUsable(page, errors, `settings / ${label} / ${persona}`, info, '[role=dialog]');
      }
      await page.keyboard.press('Escape');
      await expect(dialog).toHaveCount(0);
      // Close button.
      await openAccountMenu(page);
      await page.getByRole('menuitem').first().click();
      await page.getByRole('button', { name: 'Close settings' }).click();
      await expect(dialog).toHaveCount(0);
      // Backdrop click.
      await openAccountMenu(page);
      await page.getByRole('menuitem').first().click();
      await page.locator('.scrim').click({ position: { x: 5, y: 5 } });
      await expect(dialog).toHaveCount(0);
    });
  });
}

test('Run setup again, from Settings, opens the wizard', async ({ page }) => {
  await openApp(page, '/jobs', 'componentsPresent');
  await openAccountMenu(page);
  await page.getByRole('menuitem').first().click();
  await page.getByRole('button', { name: 'Run setup again' }).click();
  await expect(page).toHaveURL(/\/welcome$/);
  await expect(page.getByRole('dialog', { name: 'Settings' })).toHaveCount(0);
});

test('the feedback sheet opens from the account menu and closes on Escape', async ({ page }, info) => {
  const errors = await openApp(page, '/jobs', 'signedIn');
  await openAccountMenu(page);
  await page.getByRole('menuitem', { name: 'Send feedback' }).click();
  const dialog = page.getByRole('dialog', { name: 'Send feedback' });
  await expect(dialog).toBeVisible();
  await expectUsable(page, errors, 'feedback sheet', info, '.tb-sheet');
  await page.keyboard.press('Escape');
  await expect(dialog).toHaveCount(0);
});

test('an application card opens its details, and its menu closes on an outside click', async ({ page }, info) => {
  const errors = await openApp(page, '/applications', 'signedIn');
  await page.getByRole('group', { name: 'View' }).getByRole('button', { name: 'Board' }).click();
  const menu = page.locator('details.menu').first();
  await menu.locator('summary').click();
  await expect(menu).toHaveAttribute('open', '');
  await page.locator('main').click({ position: { x: 5, y: 5 } });
  await expect(menu).not.toHaveAttribute('open', '');
  await page.getByRole('button', { name: /^Details of Product Designer/ }).first().click();
  const dialog = page.getByRole('dialog', { name: /Product Designer/ });
  await expect(dialog).toBeVisible();
  await expect(dialog.getByText('Thanks for applying')).toBeVisible();
  await expect(dialog.getByRole('region', { name: 'Links' }).getByText('https://boards.greenhouse.io/initech/jobs/1')).toBeVisible();
  await expect(dialog.getByRole('region', { name: 'Documents' }).getByText('Cover letter: Initech')).toBeVisible();
  await dialog.getByRole('button', { name: 'Read the whole email' }).click();
  await expect(dialog.getByText('Someone will be in touch')).toBeVisible();
  await expectUsable(page, errors, 'application details', info, '.tb-sheet');
  await page.keyboard.press('Escape');
  await expect(dialog).toHaveCount(0);
});

test('every side-nav link goes to its page', async ({ page }) => {
  await openApp(page, '/', 'signedIn');
  const links = page.getByRole('navigation', { name: 'Sections' }).getByRole('link');
  const n = await links.count();
  // Setup sits above Home while it is live, so nine sections plus Setup.
  expect(n).toBe(10);
  await expect(links.first()).toHaveText('Setup');
  for (let i = 0; i < n; i++) {
    const link = links.nth(i);
    await link.click();
    await expect(link).toHaveAttribute('aria-current', 'page');
    await expect(page.locator('main')).toBeVisible();
  }
});

test('chat: typing enables Send, and sending asks the assistant', async ({ page }) => {
  await openApp(page, '/', 'licensed', { chat_act: { reply: 'Hello there', did: [], waiting: 0 }, ask_model: 'Hello there', chat_edit_document: null }, { 'ceevee.chatPane': 'open' });
  const box = page.getByRole('textbox').last();
  const send = page.getByRole('button', { name: 'Send' }).last();
  await expect(send).toBeDisabled();
  await expect(send).toHaveAttribute('title', /Type a message/);
  await box.fill('hi');
  await expect(send).toBeEnabled();
  await send.click();
  await expect.poll(async () => (await calls(page)).some((c) => ['chat_act', 'ask_model'].includes(c.cmd))).toBe(true);
});

test('applications: opens as a list, and as the board only after the board was last chosen', async ({ page }) => {
  await openApp(page, '/applications', 'signedIn');
  const view = page.getByRole('group', { name: 'View' });
  await expect(view.getByRole('button', { name: 'Table' })).toHaveAttribute('aria-pressed', 'true');
  await view.getByRole('button', { name: 'Board' }).click();
  await page.reload();
  await expect(page.getByRole('group', { name: 'View' }).getByRole('button', { name: 'Board' })).toHaveAttribute('aria-pressed', 'true');
});

async function openTab(page: Page, name: string) {
  await openAccountMenu(page);
  await page.getByRole('menuitem').first().click();
  const dialog = page.getByRole('dialog', { name: 'Settings' });
  await dialog.getByRole('navigation', { name: 'Settings sections' }).getByRole('button', { name }).click();
  return dialog;
}

test('Settings, Backups: restoring asks first, can be cancelled, and works for a listed backup and a file', async ({ page }, info) => {
  const errors = await openApp(page, '/jobs', 'signedIn');
  const dialog = await openTab(page, 'Backups');
  await dialog.getByRole('button', { name: /^Restore the backup from/ }).click();
  const confirm = dialog.getByRole('group', { name: 'Restore this backup' });
  await expect(confirm).toBeVisible();
  await expectUsable(page, errors, 'settings / Backups / restore', info, '[role=dialog]');
  await confirm.getByRole('button', { name: 'Cancel' }).click();
  await expect(confirm).toHaveCount(0);
  expect((await calls(page)).filter((c) => c.cmd === 'restore_backup')).toHaveLength(0);

  await dialog.getByRole('button', { name: 'Restore from a file…' }).click();
  await expect(confirm).toContainText('ceevee-backup-2026-11-01-020000.db');
  await confirm.getByRole('button', { name: 'Restore and restart' }).click();
  await expect.poll(async () => (await calls(page)).filter((c) => c.cmd === 'restore_backup').length).toBe(1);
});

test('Settings, Privacy: deleting everything needs the word typed first', async ({ page }, info) => {
  const errors = await openApp(page, '/jobs', 'signedIn');
  const dialog = await openTab(page, 'Privacy and about');
  await dialog.getByRole('button', { name: 'Delete all my data…' }).click();
  const go = dialog.getByRole('button', { name: 'Delete and restart' });
  await expect(go).toBeDisabled();
  await expectUsable(page, errors, 'settings / Privacy / delete', info, '[role=dialog]');
  await dialog.getByLabel('Type delete to confirm').fill('Delete');
  await dialog.getByLabel('Delete my backups too').uncheck();
  await go.click();
  await expect.poll(async () => (await calls(page)).filter((c) => c.cmd === 'delete_all_data').map((c) => c.args)).toEqual([{ backups: false }]);
});

test('Settings, General: opening at login can be switched off', async ({ page }) => {
  await openApp(page, '/jobs', 'signedIn');
  const dialog = await openTab(page, 'General');
  const toggle = dialog.getByRole('switch', { name: 'Open CeeVee when I sign in to this computer' });
  await expect(toggle).toHaveAttribute('aria-checked', 'true');
  await toggle.click();
  await expect(toggle).toHaveAttribute('aria-checked', 'false');
});
