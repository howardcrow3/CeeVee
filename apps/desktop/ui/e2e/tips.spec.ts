import { test, expect } from '@playwright/test';
import { expectUsable, openApp } from './usability';

test.use({ viewport: { width: 1280, height: 800 } });

test('a tip shows once, opens its article, and no second one comes the same day', async ({ page }, info) => {
  const errors = await openApp(page, '/', 'licensed', {}, { 'ceevee.onboardingDone': '1' });
  const tip = page.getByRole('complementary', { name: 'Tip' });
  await expect(tip).toContainText('Which jobs match me best?');
  await expectUsable(page, errors, 'tip', info);
  await page.screenshot({ path: info.outputPath('tip.png') });
  await tip.getByRole('button', { name: 'Read more' }).click();
  await expect(tip).toHaveCount(0);
  await expect(page.getByRole('complementary', { name: 'Help' }).getByRole('article')).toContainText('What you can ask CeeVee');
  await page.getByRole('link', { name: 'Job types' }).click();
  await page.getByRole('link', { name: 'Home' }).click();
  await expect(tip).toHaveCount(0);
});

test('tips can be turned off from the tip and back on in Settings, and are all under Help', async ({ page }, info) => {
  const errors = await openApp(page, '/', 'licensed', {}, { 'ceevee.onboardingDone': '1' });
  await page.getByRole('complementary', { name: 'Tip' }).getByRole('button', { name: 'Turn off tips' }).click();
  await page.getByRole('button', { name: /^Account/ }).click();
  await page.getByRole('menuitem', { name: /General/ }).or(page.getByRole('button', { name: 'General' })).first().click();
  const toggle = page.getByRole('switch', { name: 'Show tips while I work' });
  await expect(toggle).toHaveAttribute('aria-checked', 'false');
  await toggle.click();
  await expect(toggle).toHaveAttribute('aria-checked', 'true');
  await page.keyboard.press('Escape');
  await page.locator('.topbar').getByRole('button', { name: 'Help', exact: true }).click();
  const help = page.getByRole('complementary', { name: 'Help' });
  await help.getByRole('button', { name: /^Tips/ }).click();
  await expect(help.getByRole('article', { name: 'Tips' }).getByRole('listitem')).toHaveCount(24);
  await expectUsable(page, errors, 'help / tips', info, 'aside[aria-label=Help]');
  await help.getByRole('article').getByRole('button', { name: 'Read more' }).first().click();
  await expect(help.getByRole('article')).toContainText('What you can ask CeeVee');
});

for (const chat of ['closed', 'open']) {
  test(`a tip stays clear of an open job, with chat ${chat}`, async ({ page }, info) => {
    const errors = await openApp(page, '/jobs', 'licensed', {}, { 'ceevee.onboardingDone': '1', 'ceevee.chatPane': chat });
    await page.getByText('Senior Product Designer').first().click();
    const tip = page.getByRole('complementary', { name: 'Tip' });
    await expect(tip).toContainText('Check my resume');
    const edge = async () => (await tip.boundingBox())!.x + (await tip.boundingBox())!.width - (await page.getByTestId('job-detail').boundingBox())!.x;
    await expect.poll(edge).toBeLessThanOrEqual(0);
    await expectUsable(page, errors, 'tip beside a job', info, 'aside[aria-label=Tip]');
    await page.screenshot({ path: info.outputPath('tip.png') });
    await tip.getByRole('button', { name: 'Got it' }).click();
    await expect(tip).toHaveCount(0);
  });
}
