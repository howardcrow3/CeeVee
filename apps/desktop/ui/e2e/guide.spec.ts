import { test, expect } from '@playwright/test';
import { calls, expectUsable, openApp } from './usability';
import { guide } from './fixtures';

const at = '/applications/guide?id=2';

test('the guide lists everyone you will meet, with what to ask each of them', async ({ page }) => {
  await openApp(page, at, 'signedIn');
  await expect(page.getByText('You will meet Dana Reed and Luis Ortega')).toBeVisible();
  await expect(page.getByRole('heading', { name: 'What to ask Dana Reed' })).toBeVisible();
  await expect(page.getByRole('heading', { name: 'What to ask Luis Ortega' })).toBeVisible();
  await expect(page.getByText('A guess, they have not said')).toBeVisible();
});

test('people are added, corrected and removed without a save button', async ({ page }) => {
  await openApp(page, at, 'signedIn');
  const last = async () => (await calls(page)).filter((c) => c.cmd === 'interview_guide_people').pop()?.args;
  await page.getByLabel('Name of someone else you will meet').fill('Kim Lee');
  await expect.poll(last).toEqual({ id: 2, people: [{ id: 1, name: 'Dana Reed', role: 'Head of Design' }, { id: 2, name: 'Luis Ortega', role: '' }, { id: null, name: 'Kim Lee', role: '' }] });
  await expect(page.getByLabel('Name of someone else you will meet')).toHaveValue('');
  await page.getByRole('button', { name: 'Remove Dana Reed' }).click();
  await expect.poll(async () => JSON.stringify(await last())).not.toContain('Dana');
});

test('about the company: each fact leads to its page, and the website can be corrected', async ({ page }) => {
  await openApp(page, at, 'signedIn');
  const about = page.getByRole('region', { name: 'About Hooli' });
  await expect(about.getByText('About 1,200 people work there.')).toBeVisible();
  const opened = async () => (await calls(page)).filter((c) => c.cmd === 'open_posting').map((c) => c.args?.url);
  await about.getByRole('button', { name: 'Size: open the page this is from' }).click();
  await about.getByRole('button', { name: 'Their press page' }).click();
  await about.getByRole('button', { name: 'Search the news' }).click();
  await expect.poll(opened).toEqual(['https://hooli.com/about', 'https://hooli.com/press', 'https://news.google.com/search?q=%22Hooli%22']);
  await about.getByLabel('Their website').fill('hooli.xyz');
  // Nothing is sent while typing, so CeeVee does not read half an address.
  expect((await calls(page)).some((c) => c.cmd === 'interview_guide_site')).toBe(false);
  await about.getByLabel('Their website').press('Enter');
  await expect.poll(async () => (await calls(page)).find((c) => c.cmd === 'interview_guide_site')?.args).toEqual({ id: 2, address: 'hooli.xyz' });
  await expect(about.getByLabel('Their website')).toHaveValue('hooli.xyz');
});

test('news to bring up: the stories are there, and each leads to its articles', async ({ page }) => {
  await openApp(page, at, 'signedIn');
  const news = page.getByRole('region', { name: 'News to bring up' });
  await expect(news.getByText('Ask how the Austin office works with the research team.')).toBeVisible();
  await expect(news.getByRole('button', { name: 'Get the news' })).toHaveCount(0);
  await news.getByRole('button', { name: 'read it at Austin Daily' }).click();
  await expect.poll(async () => (await calls(page)).filter((c) => c.cmd === 'open_posting').map((c) => c.args?.url)).toEqual(['https://news.example/austin']);
});

test('news to bring up: with no news the guide goes without, and a job from an email has a button', async ({ page }, info) => {
  const withNews = (news: object) => ({ interview_guide: { guide: { ...guide, news }, making: false } });
  await openApp(page, at, 'signedIn', withNews({ items: [], can_ask: false }));
  await expect(page.getByRole('heading', { name: 'About Hooli' })).toBeVisible();
  await expect(page.getByText('News to bring up')).toHaveCount(0);
  const errors = await openApp(page, at, 'signedIn', withNews({ items: [], can_ask: true }));
  await expectUsable(page, errors, 'guide news', info);
  await page.getByRole('button', { name: 'Get the news' }).click();
  await expect.poll(async () => (await calls(page)).find((c) => c.cmd === 'interview_guide_news')?.args).toEqual({ id: 2 });
});

test('company news is turned off in Settings', async ({ page }) => {
  await openApp(page, '/jobs', 'signedIn');
  await page.locator('button.trigger').click();
  await page.getByRole('menuitem').first().click();
  await page.getByRole('switch', { name: 'Add company news to my interview guides' }).click();
  await expect.poll(async () => (await calls(page)).find((c) => c.cmd === 'set_company_news')?.args).toEqual({ on: false });
});

test('an answer is kept as it is typed', async ({ page }, info) => {
  const errors = await openApp(page, at, 'signedIn');
  await page.getByRole('button', { name: /How do you choose a method/ }).click();
  await expect(page.getByRole('button', { name: 'Get feedback' })).toBeDisabled();
  await expectUsable(page, errors, 'guide question', info);
  await page.getByLabel('Your answer').fill('I start with the decision.');
  await expect.poll(async () => (await calls(page)).find((c) => c.cmd === 'interview_guide_answer')?.args).toEqual({ id: 2, question: 'How do you choose a method?', answer: 'I start with the decision.' });
});

test('feedback is asked for on the answer that was written', async ({ page }) => {
  await openApp(page, at, 'signedIn');
  await page.getByRole('button', { name: /changed a decision/ }).click();
  await page.getByRole('button', { name: 'Get feedback' }).click();
  await expect.poll(async () => (await calls(page)).find((c) => c.cmd === 'interview_guide_feedback')?.args).toEqual({ id: 2, question: 'Tell us about a study that changed a decision.', answer: 'We were about to launch.' });
});

test('the interview goes to Google Calendar in one click', async ({ page }) => {
  await openApp(page, at, 'signedIn');
  await page.getByRole('button', { name: 'Add to Google Calendar' }).click();
  await expect.poll(async () => (await calls(page)).find((c) => c.cmd === 'interview_google_calendar')?.args).toEqual({ id: 2 });
});

test('one page for the day opens beside the guide and makes a PDF', async ({ page }, info) => {
  const errors = await openApp(page, at, 'signedIn');
  await page.getByRole('button', { name: 'One page for the day' }).click();
  await expect(page.getByTestId('day-sheet').getByText('Dana Reed')).toBeVisible();
  await expectUsable(page, errors, 'day sheet', info, '[data-testid=day-sheet]');
  await page.getByRole('checkbox', { name: 'A4 paper' }).check();
  await page.getByRole('button', { name: 'Make a PDF to print' }).click();
  await expect(page.getByText('It is in /tmp/Hooli, the day.pdf')).toBeVisible();
  expect((await calls(page)).find((c) => c.cmd === 'interview_day_pdf')?.args).toEqual({ id: 2, a4: true });
});

test('with no guide yet, one button makes it', async ({ page }) => {
  const none = { ...guide, ready: false, steps: [], questions: [], stories: [], asks: [], people: [], day: [], opening: '', format: '', about: { summary: '', facts: [], site: '', guessed: false, press: '' } };
  await openApp(page, at, 'signedIn', { interview_guide: { guide: none, making: false } });
  await page.getByRole('button', { name: 'Make the guide' }).click();
  await expect.poll(async () => (await calls(page)).find((c) => c.cmd === 'interview_guide_make')?.args).toEqual({ id: 2, fresh: false });
});

test('Applications leads to the guide', async ({ page }) => {
  await openApp(page, '/applications', 'signedIn', {
    list_applications: [{ id: 2, title: 'UX Researcher', company: 'Hooli', url: null, status: 'interview', applied_at: '2026-12-10', interview_at: '2099-01-12T10:00', deadline: '', follow_up_on: '', excitement: 3, origin: 'manual', review: 'confirmed', last_activity: '2026-12-12T10:00:00Z' }]
  });
  const card = page.getByRole('region', { name: 'Interview guide' });
  await expect(card.getByText('Your interview guide for Hooli is ready')).toBeVisible();
  await card.getByRole('button', { name: 'Open the guide' }).click();
  await expect(page.getByRole('heading', { name: 'Questions to expect' })).toBeVisible();
});
