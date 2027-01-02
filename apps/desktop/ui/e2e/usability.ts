/**
 * The usability contract every screen has to meet. These checks run in a real browser against the real UI.
 *
 *  1. Every visible control either works or says why not: a disabled (or inert) control carries a reason
 *     (`title`, `aria-describedby`, or `data-reason`, on itself or an ancestor).
 *  2. Every visible, enabled control actually receives a click: the element at its centre point is the
 *     control (or part of it), not an overlay, a clipped panel or something scrolled out of reach.
 *  3. Every control has a name a person (or screen reader) can read.
 *  4. Nothing on the page throws, and no command is called that the test fixtures do not know.
 */
import { expect, type Page, type TestInfo } from '@playwright/test';
import { installTauriMock } from './playwright-mock';
import { fixtures, type Persona } from './fixtures';

export type Report = { problems: string[]; checked: number };

/** Open a page in a starting state, with the mocked backend, and fail the test on any script error. */
export async function openApp(page: Page, path: string, persona: Persona, extra: Record<string, unknown> = {}, storageOverride: Record<string, string> = {}): Promise<string[]> {
  const { fixtures: fx, storage } = fixtures(persona);
  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(`pageerror: ${e.message}`));
  page.on('console', (m) => {
    if (m.type() === 'error') errors.push(`console: ${m.text()}`);
  });
  await page.addInitScript(installTauriMock, { fixtures: { ...fx, ...extra }, storage: { ...storage, ...storageOverride } });
  await page.goto(path);
  await page.waitForLoadState('networkidle');
  return errors;
}

export async function unmockedCommands(page: Page): Promise<string[]> {
  return page.evaluate(() => [...new Set((window as unknown as { __unmocked: string[] }).__unmocked)]);
}

export async function calls(page: Page): Promise<{ cmd: string; args: Record<string, unknown> }[]> {
  return page.evaluate(() => (window as unknown as { __calls: { cmd: string; args: Record<string, unknown> }[] }).__calls);
}

/** Runs in the page: returns one line per usability problem. */
function audit(scope: string | null): Report {
  const problems: string[] = [];
  let checked = 0;
  const sel = 'button, a[href], input, select, textarea, summary, [role=button], [role=menuitem], [role=tab], [role=switch], [role=checkbox]';
  const visible = (el: Element) => {
    const r = el.getBoundingClientRect();
    const s = getComputedStyle(el);
    if (r.width === 0 || r.height === 0 || s.visibility === 'hidden' || s.display === 'none' || Number(s.opacity) === 0) return false;
    // Inside a closed <details> or an aria-hidden / hidden tree.
    if (el.closest('[hidden], [aria-hidden=true], details:not([open]) > :not(summary)')) return false;
    return true;
  };
  const describe = (el: Element) => {
    const t = (el.getAttribute('aria-label') || (el as HTMLElement).innerText || el.getAttribute('title') || el.getAttribute('placeholder') || el.getAttribute('name') || '').trim().replace(/\s+/g, ' ').slice(0, 40);
    return `<${el.tagName.toLowerCase()}${(el as HTMLInputElement).type ? ':' + (el as HTMLInputElement).type : ''}> "${t}"`;
  };
  const hasReason = (el: Element) => {
    for (let n: Element | null = el; n; n = n.parentElement) {
      if (n.getAttribute('title') || n.getAttribute('aria-describedby') || n.hasAttribute('data-reason') || n.getAttribute('aria-busy') === 'true') return true;
    }
    return false;
  };
  const name = (el: Element) => {
    const i = el as HTMLInputElement;
    if (el.getAttribute('aria-label') || el.getAttribute('aria-labelledby') || el.getAttribute('title')) return true;
    if (i.labels && i.labels.length && [...i.labels].some((l) => l.innerText.trim())) return true;
    if (el.closest('label') && (el.closest('label') as HTMLElement).innerText.trim()) return true;
    if ((el as HTMLElement).innerText?.trim()) return true;
    if (el.tagName === 'INPUT' && (el.getAttribute('placeholder') || ['submit', 'button'].includes(i.type))) return true;
    return !!el.querySelector('img[alt], svg title');
  };

  const root = scope ? document.querySelector(scope) : document;
  if (!root) return { problems: [`scope not found: ${scope}`], checked: 0 };
  for (const el of root.querySelectorAll(sel)) {
    // Elements that are visually hidden by design (custom checkboxes keep their input offscreen).
    const r = el.getBoundingClientRect();
    if (!visible(el) || (r.width <= 1 && r.height <= 1)) continue;
    if ((el as HTMLInputElement).type === 'hidden') continue;
    checked++;
    const dead = (el as HTMLButtonElement).disabled || el.getAttribute('aria-disabled') === 'true' || !!el.closest('[inert]');
    if (!name(el)) problems.push(`no readable name: ${describe(el)}`);
    if (dead) {
      if (!hasReason(el)) problems.push(`disabled with no reason (add title / aria-describedby / data-reason, or aria-busy while it works): ${describe(el)}`);
      continue;
    }
    // Is it covered? Scroll it into view first, then ask what is at its centre.
    (el as HTMLElement).scrollIntoView({ block: 'center', inline: 'center' });
    const b = el.getBoundingClientRect();
    const cx = Math.min(Math.max(b.left + b.width / 2, 0), innerWidth - 1);
    const cy = Math.min(Math.max(b.top + b.height / 2, 0), innerHeight - 1);
    const top = document.elementFromPoint(cx, cy);
    const ok = !!top && (el === top || el.contains(top) || top.contains(el) || (!!(el as HTMLInputElement).labels && [...(el as HTMLInputElement).labels!].some((l) => l.contains(top))));
    if (!ok) problems.push(`click is blocked by <${top?.tagName.toLowerCase()} class="${top?.className?.toString().slice(0, 30)}">: ${describe(el)}`);
    if (b.width < 12 || b.height < 12) problems.push(`target smaller than 12px: ${describe(el)} (${Math.round(b.width)}x${Math.round(b.height)})`);
  }
  return { problems, checked };
}

/** Assert the whole visible page meets the contract. */
/** `scope` limits the audit to an open menu or dialog, because the page behind it is covered on purpose. */
export async function expectUsable(page: Page, errors: string[], what: string, info?: TestInfo, scope: string | null = null): Promise<void> {
  const r = await page.evaluate(audit, scope);
  const unmocked = await unmockedCommands(page);
  const all = [...r.problems, ...errors.filter((e) => !/Failed to load resource/.test(e)), ...unmocked.map((c) => `command has no test fixture: ${c}`)];
  info?.annotations.push({ type: 'controls', description: `${what}: ${r.checked} checked` });
  expect(all, `${what}: ${r.checked} controls checked`).toEqual([]);
  expect(r.checked, `${what} should have controls`).toBeGreaterThan(0);
}
