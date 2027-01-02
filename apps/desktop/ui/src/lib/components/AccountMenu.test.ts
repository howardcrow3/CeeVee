// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen } from '@testing-library/svelte';

vi.mock('$lib/bindings', () => ({
  commands: {
    getProfileView: async () => ({ status: 'ok', data: { full_name: 'Howard Crow', email: 'h@work.test' } }),
    listMailAccounts: async () => ({ status: 'ok', data: [{ id: 1, provider: 'gmail', address: 'howard@gmail.test', last_synced_at: null }] })
  }
}));
vi.mock('$lib/license-ui.svelte', () => ({
  licenseUi: { view: { state: 'licensed', days_left: null, ends_at: null, key_hint: null, seats: 2, read_only: false, note: null, store: false } },
  refreshLicense: async () => {},
  openBuyPage: () => buy()
}));
const buy = vi.hoisted(() => vi.fn());
const openSettings = vi.fn();
vi.mock('$lib/settings-ui.svelte', () => ({ openSettings: (id: string) => openSettings(id) }));

import AccountMenu from './AccountMenu.svelte';

const trigger = () => screen.getByRole('button', { name: /account/i, expanded: false });

const licensed = { state: 'licensed', days_left: null, ends_at: null, key_hint: null, seats: 2, read_only: false, note: null, store: false };
beforeEach(async () => {
  ((await import('$lib/license-ui.svelte')).licenseUi as { view: unknown }).view = licensed;
  localStorage.clear();
  openSettings.mockClear();
});
afterEach(cleanup);

async function openMenu(props: { canFeedback?: boolean; onfeedback?: () => void } = { canFeedback: true }) {
  render(AccountMenu, props);
  await fireEvent.click(trigger());
  return screen.findByRole('menu', { name: 'Account' });
}

describe('account menu', () => {
  it('shows Buy only when the trial is nearly over or ended', async () => {
    const { licenseUi } = await import('$lib/license-ui.svelte');
    const base = { state: 'trial', days_left: 10, ends_at: null, key_hint: null, seats: null, read_only: false, note: null, store: false } as never;
    for (const [view, expectBuy] of [[base, false], [{ ...(base as object), days_left: 2 }, true], [{ ...(base as object), state: 'expired', days_left: null }, true]] as const) {
      (licenseUi as { view: unknown }).view = view;
      await openMenu();
      expect(!!screen.queryByRole('button', { name: 'Buy' })).toBe(expectBuy);
      if (expectBuy) {
        await fireEvent.click(screen.getByRole('button', { name: 'Buy' }));
        expect(buy).toHaveBeenCalled();
        expect(screen.queryByRole('menu')).toBeNull();
      }
      cleanup();
    }
  });

  it('shows one header with name, email and the license tag, and no extra blocks', async () => {
    await openMenu();
    expect(await screen.findByText('Howard Crow')).toBeTruthy();
    expect(await screen.findByText('howard@gmail.test')).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Licensed' })).toBeTruthy();
    expect(screen.queryByText(/read recruiter replies/i)).toBeNull();
    expect(screen.queryByText(/sign out/i)).toBeNull();
    expect(screen.queryByRole('button', { name: 'Buy' })).toBeNull();
  });

  it('opens the matching settings tab from every category and closes', async () => {
    const { settingsTabs } = await import('$lib/settings');
    for (const t of settingsTabs) {
      await openMenu();
      await fireEvent.click(screen.getByRole('menuitem', { name: t.label }));
      expect(openSettings).toHaveBeenLastCalledWith(t.id);
      expect(screen.queryByRole('menu')).toBeNull();
      cleanup();
    }
  });

  it('the license tag opens General settings', async () => {
    await openMenu();
    await fireEvent.click(screen.getByRole('button', { name: 'Licensed' }));
    expect(openSettings).toHaveBeenCalledWith('general');
    expect(screen.queryByRole('menu')).toBeNull();
  });

  it('Send feedback calls back and closes; hidden when feedback is unavailable', async () => {
    const onfeedback = vi.fn();
    await openMenu({ canFeedback: true, onfeedback });
    await fireEvent.click(screen.getByRole('menuitem', { name: 'Send feedback' }));
    expect(onfeedback).toHaveBeenCalledOnce();
    expect(screen.queryByRole('menu')).toBeNull();
    cleanup();
    await openMenu({ canFeedback: false });
    expect(screen.queryByRole('menuitem', { name: 'Send feedback' })).toBeNull();
  });

  it('the three theme icons have names, mark the current one, and switch the theme', async () => {
    await openMenu();
    const group = screen.getByRole('group', { name: 'Theme' });
    expect(group.querySelectorAll('button').length).toBe(3);
    await fireEvent.click(screen.getByRole('button', { name: 'Dark' }));
    expect(document.documentElement.getAttribute('data-theme')).toBe('dark');
    expect(screen.getByRole('button', { name: 'Dark' }).getAttribute('aria-pressed')).toBe('true');
    await fireEvent.click(screen.getByRole('button', { name: 'Light' }));
    expect(document.documentElement.getAttribute('data-theme')).toBe('light');
    await fireEvent.click(screen.getByRole('button', { name: 'Match system' }));
    expect(document.documentElement.hasAttribute('data-theme')).toBe(false);
    expect(screen.getByRole('menu')).toBeTruthy(); // changing theme keeps the menu open
  });

  it('closes on Escape and on a click outside, but not on a click inside', async () => {
    await openMenu();
    await fireEvent.click(screen.getByText('Howard Crow'));
    expect(screen.getByRole('menu')).toBeTruthy();
    await fireEvent.keyDown(window, { key: 'Escape' });
    expect(screen.queryByRole('menu')).toBeNull();
    await fireEvent.click(trigger());
    expect(screen.getByRole('menu')).toBeTruthy();
    await fireEvent.click(document.body);
    expect(screen.queryByRole('menu')).toBeNull();
  });
});
