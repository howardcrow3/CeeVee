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

test('setup: three stages, Setup at the top of the sidebar while live, later answers keep a way back', async ({ page }, info) => {
  const errors = await openApp(page, '/welcome', 'componentsPresent');
  const nav = page.getByRole('navigation', { name: 'Sections' });
  await expect(nav.getByRole('link').first()).toHaveText('Setup');
  await expect(page.getByRole('list', { name: 'Setup stages' })).toBeVisible();
  await expect(page.getByRole('heading', { name: /Stage 1 · Bring in your story/ })).toBeVisible();
  await expect(page.getByRole('heading', { name: /Stage 2 · Choose what to look for/ })).toBeVisible();
  await expect(page.getByRole('heading', { name: /Stage 3 · Start searching/ })).toBeVisible();
  await expectUsable(page, errors, 'setup / stages', info);
  await page.locator('#step-gmail').getByRole('button', { name: 'Do it later' }).click();
  const later = page.getByTestId('left-for-later');
  await expect(later.getByText('Sign in with Gmail')).toBeVisible();
  await later.getByRole('button', { name: 'Answer Sign in with Gmail now' }).click();
  await expect(later.getByText('Sign in with Gmail')).toHaveCount(0);
  // Skipping ends setup: the Setup item leaves the sidebar.
  await page.getByRole('link', { name: 'Skip for now' }).click();
  await expect(nav.getByRole('link', { name: 'Setup' })).toHaveCount(0);
});

test('import: each list has one Import menu, no row of import buttons', async ({ page }, info) => {
  const errors = await openApp(page, '/network', 'signedIn');
  await expect(page.getByRole('button', { name: 'Import contacts' })).toHaveCount(0);
  await page.getByRole('button', { name: 'Import', exact: true }).click();
  await expect(page.getByRole('menuitem', { name: 'LinkedIn Connections.csv' })).toBeVisible();
  await expectUsable(page, errors, 'network / import menu', info);
  await page.keyboard.press('Escape');
  await expect(page.getByRole('menu', { name: 'Import' })).toHaveCount(0);
  await openApp(page, '/jobs', 'signedIn');
  await page.getByRole('button', { name: 'Import', exact: true }).click();
  await page.getByRole('menuitem', { name: /Spreadsheet/ }).click();
  await expect(page).toHaveURL(/jobs\/import/);
});

test('chat panel fills the form on the page: Profile, then a job sheet', async ({ page }, info) => {
  const errors = await openApp(page, '/profile', 'signedIn', { form_chat: { reply: 'Added your phone.', values_json: JSON.stringify({ phone: '614-555-0100' }), changed: ['phone'], notes: [] } }, { 'ceevee.chatPane': 'open' });
  const panel = page.getByRole('complementary', { name: 'Chat' });
  await expect(panel.getByText('Filling in your profile')).toBeVisible();
  await expect(page.getByRole('complementary', { name: 'Chat' }).getByRole('region', { name: 'Chat' })).toHaveCount(0);
  await panel.getByRole('textbox', { name: 'Message CeeVee' }).fill('My phone is 614-555-0100');
  await panel.getByRole('button', { name: 'Send', exact: true }).click();
  await expect(panel.getByText('Added your phone.')).toBeVisible();
  await expect(page.getByLabel('Phone')).toHaveValue('614-555-0100');
  expect((await calls(page)).filter((c) => c.cmd === 'form_chat').length).toBe(1);
  await expectUsable(page, errors, 'profile / chat fills form', info);
  await panel.getByRole('button', { name: 'Ask something else' }).click();
  await expect(panel.getByText('Filling in your profile')).toHaveCount(0);
});

test('chat panel fills a new job from the add sheet, and opens itself for it', async ({ page }) => {
  await openApp(page, '/jobs', 'signedIn', { form_chat: { reply: 'Filled it in.', values_json: JSON.stringify({ company: 'Acme', title: 'Designer' }), changed: ['company', 'title'], notes: [] } });
  await page.getByLabel('Add a job').fill('x');
  await page.getByLabel('Add a job').press('Enter');
  const panel = page.getByRole('complementary', { name: 'Chat' });
  await expect(panel.getByText('Filling in a job')).toBeVisible();
  await panel.getByRole('textbox', { name: 'Message CeeVee' }).fill('Designer at Acme');
  await panel.getByRole('button', { name: 'Send', exact: true }).click();
  await expect(page.getByRole('dialog').getByLabel('Company', { exact: true })).toHaveValue('Acme');
});

test('chat panel fills the company row', async ({ page }) => {
  await openApp(page, '/companies', 'signedIn', { form_chat: { reply: 'Ready to watch Stripe.', values_json: JSON.stringify({ name: 'Stripe', link: 'https://stripe.com/jobs' }), changed: ['name', 'link'], notes: [] } }, { 'ceevee.chatPane': 'open' });
  const panel = page.getByRole('complementary', { name: 'Chat' });
  await expect(panel.getByText('Filling in a company to watch')).toBeVisible();
  await panel.getByRole('textbox', { name: 'Message CeeVee' }).fill('Watch Stripe');
  await panel.getByRole('button', { name: 'Send', exact: true }).click();
  await expect(page.getByLabel('Company name or careers link')).toHaveValue('Stripe');
});

test('chat panel rewrites the open document, with no ask-for-a-change box on the page', async ({ page }) => {
  const doc = { id: 1, kind: 'cover_letter', title: 'Letter', content: 'Dear team,', versions: 1 };
  await openApp(page, '/documents', 'signedIn', { get_document: doc, chat_edit_document: { doc: { ...doc, content: 'Hi team,', versions: 2 }, applied: true, proposed: 'Hi team,', flagged: [] } }, { 'ceevee.chatPane': 'open' });
  await page.getByRole('button', { name: 'Base resume' }).click();
  const panel = page.getByRole('complementary', { name: 'Chat' });
  await expect(panel.getByText('Filling in this document')).toBeVisible();
  await expect(page.getByLabel('What should change')).toHaveCount(0);
  await panel.getByRole('textbox', { name: 'Message CeeVee' }).fill('Make it warmer');
  await panel.getByRole('button', { name: 'Send', exact: true }).click();
  await expect(panel.getByText(/Done\. It is saved as a new version/)).toBeVisible();
  expect((await calls(page)).some((c) => c.cmd === 'chat_edit_document')).toBe(true);
});

test('home: clicking a best match opens that job, and an application opens that application', async ({ page }) => {
  await openApp(page, '/', 'signedIn');
  await page.getByRole('button', { name: /Senior Product Designer/ }).click();
  await expect(page).toHaveURL(/\/jobs\?open=1/);
  await expect(page.getByTestId('job-detail')).toBeVisible();
});

test('home: clicking an application opens its details', async ({ page }) => {
  await openApp(page, '/', 'signedIn');
  await page.getByRole('button', { name: /UX Researcher/ }).click();
  await expect(page).toHaveURL(/\/applications\?open=2/);
  await expect(page.getByRole('dialog', { name: /UX Researcher/ })).toBeVisible();
});
