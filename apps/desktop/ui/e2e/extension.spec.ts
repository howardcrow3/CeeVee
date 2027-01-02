// The browser extension in a real browser: the fill button shows where an application is (and only
// there), and fills it. The CeeVee app is a small stand-in on the port the extension looks for.
import { chromium, expect, test, type BrowserContext, type Page } from '@playwright/test';
import { cpSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { createServer, type Server } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

type Field = { id: string; label: string; kind: string; options: string[]; required: boolean };
let asked: Field[] = [];
/** What the stand-in app was sent from a job search page. */
const captured: { jobs: { url: string }[]; show: boolean }[] = [];
const ANSWERS: [RegExp, string][] = [
  [/first name/i, 'Ada'],
  [/last name/i, 'Lovelace'],
  [/email/i, 'ada@example.com'],
  [/linkedin/i, 'https://linkedin.com/in/ada'],
  [/on-site/i, 'Yes'],
  [/authorized/i, 'Yes'],
  [/sponsorship/i, 'No'],
  [/veteran/i, 'Decline to answer'],
  [/relocate/i, 'No']
];

/** What the app would answer: known fields filled, the resume attached. */
function planFor(fields: Field[]) {
  asked = fields;
  const steps = [];
  for (const f of fields) {
    const value = ANSWERS.find(([re]) => re.test(f.label))?.[1];
    if (f.kind === 'file' && /resume/i.test(f.label)) steps.push({ field_id: f.id, action: 'upload', value: 'resume' });
    else if (value && (f.kind !== 'select' || f.options.includes(value))) steps.push({ field_id: f.id, action: 'fill', value });
  }
  return { steps, checklist: [], ready_to_submit: true };
}

const fields = `
  <label for="first">* First name</label><input id="first"><label for="last">* Last name</label><input id="last">
  <label for="email">* Email</label><input id="email">`;

// Like my.greenhouse.io: a modal dialog that closes on Escape or a press outside it, an upload button that only
// says "Attach", and a script-built dropdown that opens on mouseup.
const portal = `<input placeholder="Search jobs"><input placeholder="Location"><input placeholder="Keyword"><button id="apply">Apply</button>
<dialog id="d" style="transform:translateX(0)">${fields}
  <div role="group" aria-labelledby="cv-name"><div id="cv-name">Resume/CV*</div><label for="cv">Attach</label><input type="file" id="cv"></div>
  <label for="li">LinkedIn Profile*</label><input id="li">
  <label for="onsite">Can you work on-site?*</label><input id="onsite" role="combobox" aria-haspopup="true"><span id="chosen"></span>
</dialog><script>
  const close = () => d.close();
  apply.onclick = () => d.showModal();
  document.addEventListener('keydown', (e) => e.key === 'Escape' && close());
  document.addEventListener('pointerdown', (e) => d.open && !d.contains(e.target) && close(), true);
  onsite.onmouseup = () => {
    if (document.getElementById('list')) return;
    onsite.setAttribute('aria-controls', 'list');
    onsite.insertAdjacentHTML('afterend', '<ul id="list" role="listbox"><li role="option">Yes</li><li role="option">No</li></ul>');
    for (const o of list.children) o.onclick = () => { chosen.textContent = o.textContent; list.remove(); };
  };
  onsite.onblur = () => document.getElementById('list')?.remove();
</script>`;

// Like jobs.workable.com: a search page that turns into the application without loading a new page.
const search = `<main id="m"><input placeholder="Job title"><input placeholder="Location"><input type="checkbox"></main>
<button id="apply" onclick="history.pushState({}, '', '/search?selectedJobId=1'); m.innerHTML = document.getElementById('f').innerHTML">Apply</button>
<template id="f">${fields}</template>`;

// Like SmartRecruiters: every field is a web component with the input in its shadow root.
const components = `<x-field label="First name"></x-field><x-field label="Last name"></x-field><x-field label="Email"></x-field><script>
  customElements.define('x-field', class extends HTMLElement {
    connectedCallback() { setTimeout(() => (this.attachShadow({ mode: 'open' }).innerHTML = '<input>'), 600); }
  });
</script>`;

// The ways live forms ask a question with a fixed set of answers.
const choices = `${fields}
  <!-- Lever: words in a plain block above the list, the label around each choice -->
  <div><div class="application-label"><div class="text">Are you legally authorized to work here?<span>✱</span></div></div>
    <ul><li><label><input type="radio" name="auth" value="Yes" required><span>Yes</span></label></li><li><label><input type="radio" name="auth" value="No"><span>No</span></label></li></ul></div>
  <!-- Ashby: a pair of buttons over a hidden checkbox. With no type they would also submit the form, which would reload this page. -->
  <div><label for="spon" class="_heading_1 _required_2">Will you require sponsorship?</label><form><div role="group" id="spon-group"><button aria-pressed="false">Yes</button><button aria-pressed="false">No</button><input type="checkbox" id="spon" tabindex="-1"></div></form></div>
  <!-- A fieldset with the round buttons hidden behind their labels -->
  <fieldset><legend>Veteran status</legend><input type="radio" name="vet" id="v1" style="position:absolute;width:0;height:0;opacity:0"><label for="v1">I am a veteran</label><input type="radio" name="vet" id="v2" style="position:absolute;width:0;height:0;opacity:0"><label for="v2">Decline to answer</label></fieldset>
  <!-- Built by script, no form controls at all -->
  <div role="radiogroup" aria-labelledby="rel"><span id="rel">Would you relocate?</span><div role="radio" aria-checked="false" tabindex="0">Yes</div><div role="radio" aria-checked="false" tabindex="0">No</div></div>
  <!-- One CeeVee has no answer for -->
  <fieldset><legend>Do you like tea?</legend><label><input type="radio" name="tea">Yes</label><label><input type="radio" name="tea">No</label></fieldset>
  <script>
    for (const [sel, attr] of [['#spon-group button', 'aria-pressed'], ['[role=radio]', 'aria-checked']])
      for (const b of document.querySelectorAll(sel)) b.onclick = () => {
        const on = b.getAttribute(attr) === 'true';
        for (const x of document.querySelectorAll(sel)) x.setAttribute(attr, 'false');
        b.setAttribute(attr, String(!on));
      };
  </script>`;

function captureReply(r: (typeof captured)[number]) {
  captured.push(r);
  return { new: r.show ? 0 : r.jobs.length, duplicates: r.show ? r.jobs.length : 0, blocked: 0, shown: r.show };
}

const listing = (n: number) => `<li><a class="jcs-JobTitle" data-jk="0000000${n}">Nurse ${n}</a><span data-testid="company-name">Acme</span></li>`;
const results = `<ul id="r">${listing(1)}${listing(2)}</ul><button id="more" onclick="r.insertAdjacentHTML('beforeend', '${listing(3).replace(/"/g, '&quot;')}')">More</button>`;

const signIn = `<label for="n">Full name</label><input id="n"><label for="e">Email</label><input id="e"><input type="password">`;

test.describe.configure({ mode: 'serial' });
let app: Server;
let context: BrowserContext;
let page: Page;

test.beforeAll(async () => {
  app = createServer((req, res) => {
    let body = '';
    req.on('data', (d) => (body += d)).on('end', () => {
      const reply =
        req.url === '/ping' ? { app: 'CeeVee' }
        : req.url === '/pair' ? { id: 'p1' }
        : req.url === '/pair/p1' ? { state: 'approved', token: 't' }
        : req.url === '/capture' ? captureReply(JSON.parse(body))
        : req.url === '/plan' ? planFor(JSON.parse(body).fields)
        : { file_name: 'resume.pdf', data_base64: Buffer.from('%PDF').toString('base64') };
      res.setHeader('Content-Type', 'application/json').end(JSON.stringify(reply));
    });
  });
  await new Promise<void>((ready) => app.listen(47831, '127.0.0.1', ready));
  // A copy that may also reach the made-up company site, standing in for the toolbar press that allows it.
  const dir = mkdtempSync(join(tmpdir(), 'ceevee-ext-'));
  cpSync(join(import.meta.dirname, '../../../../extension'), dir, { recursive: true });
  const manifest = JSON.parse(readFileSync(join(dir, 'manifest.json'), 'utf8'));
  manifest.host_permissions.push('https://careers.acme.example/*');
  writeFileSync(join(dir, 'manifest.json'), JSON.stringify(manifest));
  const executablePath = process.env.CEEVEE_E2E_CHROMIUM || undefined;
  context = await chromium.launchPersistentContext('', {
    ...(executablePath ? { executablePath } : { channel: 'chromium' }),
    args: [`--disable-extensions-except=${dir}`, `--load-extension=${dir}`]
  });
  const pages: Record<string, string> = {
    'my.greenhouse.io': portal,
    'jobs.workable.com': search,
    'jobs.smartrecruiters.com': components,
    'jobs.lever.co': choices,
    'www.indeed.com': results,
    'acme.icims.com': signIn,
    'careers.acme.example': fields
  };
  await context.route(/^https:/, (r) =>
    r.fulfill({ contentType: 'text/html; charset=utf-8', body: `<!doctype html><title>Jobs</title><body>${pages[new URL(r.request().url()).hostname] ?? ''}` })
  );
  page = await context.newPage();
});

test.afterAll(async () => {
  await context?.close();
  app?.close();
});

const button = () => page.locator('[data-ceevee="fill"]');
/** The button is in a closed shadow root, so press it where it is, as a person would. */
async function pressFill() {
  const b = (await button().boundingBox())!;
  await page.mouse.click(b.x + b.width / 2, b.y + b.height / 2);
}
/** Long enough for the script to have looked at the page. */
const settle = () => page.waitForTimeout(700);

test('fills an application that opens as a pop-up in the Greenhouse portal', async () => {
  await page.goto('https://my.greenhouse.io/dashboard');
  await settle();
  await expect(button()).toHaveCount(0);
  await page.click('#apply');
  await expect(button()).toBeVisible();
  await pressFill();
  await expect(page.locator('#chosen')).toHaveText('Yes');
  await expect(page.locator('#first')).toHaveValue('Ada');
  await expect(page.locator('#li')).toHaveValue('https://linkedin.com/in/ada');
  expect(await page.locator('#cv').evaluate((el: HTMLInputElement) => el.files?.[0]?.name)).toBe('resume.pdf');
  await expect(page.locator('#d')).toBeVisible();
  await page.evaluate(() => document.querySelector('dialog')!.close());
  await expect(button()).toHaveCount(0);
});

test('fills an application that replaces the Workable search page', async () => {
  await page.goto('https://jobs.workable.com/search?query=pm');
  await settle();
  await expect(button()).toHaveCount(0);
  await page.click('#apply');
  await expect(button()).toBeVisible();
  await pressFill();
  await expect(page.locator('#email')).toHaveValue('ada@example.com');
});

test('fills fields inside web components', async () => {
  await page.goto('https://jobs.smartrecruiters.com/oneclick-ui/company/Acme/publication/1');
  await expect(button()).toBeVisible();
  await pressFill();
  await expect(page.locator('x-field input').first()).toHaveValue('Ada');
  await expect(page.locator('x-field input').last()).toHaveValue('ada@example.com');
});

test('answers radio buttons and Yes / No buttons, once per question', async () => {
  await page.goto('https://jobs.lever.co/acme/1/apply');
  await expect(button()).toBeVisible();
  const check = async () => {
    await expect(page.locator('[role=radio]').last()).toHaveAttribute('aria-checked', 'true');
    await expect(page.locator('input[name=auth][value=Yes]')).toBeChecked();
    await expect(page.locator('#spon-group button').last()).toHaveAttribute('aria-pressed', 'true');
    await expect(page.locator('#v2')).toBeChecked();
    await expect(page.locator('input[name=tea]:checked')).toHaveCount(0);
  };
  await pressFill();
  await check();
  expect(asked.filter((f) => f.kind === 'select').map((f) => [f.label, f.options, f.required])).toEqual([
    ['Are you legally authorized to work here?', ['Yes', 'No'], true],
    ['Will you require sponsorship?', ['Yes', 'No'], true],
    ['Veteran status', ['I am a veteran', 'Decline to answer'], false],
    ['Would you relocate?', ['Yes', 'No'], false],
    ['Do you like tea?', ['Yes', 'No'], false]
  ]);
  expect(asked.some((f) => f.kind === 'checkbox')).toBe(false);
  // Filling again must not clear a button that is already pressed.
  await settle();
  await pressFill();
  await settle();
  await check();
});

/** The words in the "send jobs" panel. Its shadow root is closed, so they are read through the debugger. */
async function panelText(): Promise<string> {
  const cdp = await context.newCDPSession(page);
  const { root } = await cdp.send('DOM.getDocument', { depth: -1, pierce: true });
  await cdp.detach();
  type Node = typeof root;
  const attr = (n: Node, name: string) => { const i = (n.attributes ?? []).indexOf(name); return i < 0 ? null : n.attributes![i + 1]; };
  const find = (n: Node): Node | undefined => (attr(n, 'data-ceevee') === 'send' ? n : (n.children ?? []).map(find).find(Boolean));
  const words = (n: Node): string => (n.nodeName === 'STYLE' || attr(n, 'hidden') !== null ? '' : n.nodeValue || [...(n.shadowRoots ?? []), ...(n.children ?? [])].map(words).filter((w) => w.trim()).join(' | '));
  const host = find(root);
  return host ? words(host) : '';
}
/** Press the panel's main button, the lowest one, or the last when there are two. */
async function pressPanel(up = 25) {
  const b = (await page.locator('[data-ceevee="send"]').boundingBox())!;
  await page.mouse.click(b.x + b.width / 2, b.y + b.height - up);
}

test('jobs are sent once, then the button leads to them in CeeVee', async () => {
  const urls = (i: number) => captured[i].jobs.map((j) => j.url.slice(-1)).join('');
  await page.goto('https://www.indeed.com/jobs?q=nurse');
  await expect.poll(panelText).toContain('Send 2 jobs to CeeVee');
  await page.screenshot({ path: test.info().outputPath('1-send.png') });
  // A double click sends once and does not also open CeeVee.
  await pressPanel();
  await pressPanel();
  await expect.poll(panelText).toBe('2 jobs added. Next: choose which to apply to. | Review them in CeeVee');
  await page.screenshot({ path: test.info().outputPath('2-sent.png') });
  expect(captured.map((c) => c.show)).toEqual([false]);
  await pressPanel();
  await expect.poll(panelText).toContain('Open in CeeVee now.');
  expect(captured[1].show).toBe(true);
  expect(urls(1)).toBe('12');
  // More jobs on the page: only those are offered.
  await page.click('#more');
  await expect.poll(panelText).toBe('2 jobs on this page are already in CeeVee. | Send 1 more job | Review in CeeVee');
  await page.screenshot({ path: test.info().outputPath('3-more.png') });
  await pressPanel(65);
  await expect.poll(panelText).toContain('1 job added.');
  expect(urls(2)).toBe('3');
  // Coming back to the page does not offer the same jobs again.
  await page.reload();
  await expect.poll(panelText).toBe('These 2 jobs are in CeeVee. Next: choose which to apply to. | Review them in CeeVee');
});

test('leaves sign-in pages alone', async () => {
  await page.goto('https://acme.icims.com/login');
  await settle();
  await expect(button()).toHaveCount(0);
});

test('the toolbar puts the button on a site CeeVee does not know', async () => {
  await page.goto('https://careers.acme.example/apply');
  await settle();
  await expect(button()).toHaveCount(0);
  const worker = context.serviceWorkers()[0] ?? (await context.waitForEvent('serviceworker'));
  // The same calls as popup.js.
  await worker.evaluate(async () => {
    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    const { tabs, scripting } = (globalThis as any).chrome;
    const [tab] = await tabs.query({ url: 'https://careers.acme.example/*' });
    const target = { tabId: tab.id, allFrames: true };
    await scripting.executeScript({ target, files: ['lib.js', 'choices.js', 'content.js'] });
    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    await scripting.executeScript({ target, func: () => (globalThis as any).CeeVeeFill.show() });
  });
  await expect(button()).toBeVisible();
  await pressFill();
  await expect(page.locator('#last')).toHaveValue('Lovelace');
});

test('installing opens a page that leads to the app, then connects this browser', async () => {
  const opened = () => context.pages().find((p) => p.url().endsWith('/welcome.html'));
  await expect.poll(() => !!opened()).toBe(true);
  const welcome = opened()!;
  await welcome.bringToFront();
  // Without the app: a way to get it.
  await new Promise<void>((done) => { app.close(() => done()); app.closeAllConnections(); });
  await welcome.reload();
  const get = welcome.getByRole('link', { name: 'Get CeeVee' });
  await expect(get).toBeVisible();
  await expect(get).toHaveAttribute('href', /^https:\/\/ceevee\.jobs\/\?.*#download$/);
  await expect(welcome.getByRole('button', { name: 'Connect to CeeVee' })).toBeHidden();

  // The toolbar pop-up says the same.
  const popup = await context.newPage();
  await popup.goto(welcome.url().replace('welcome.html', 'popup.html'));
  await expect(popup.getByRole('link', { name: 'Get CeeVee' })).toHaveAttribute('href', /ceevee\.jobs/);
  await expect(popup.getByRole('button')).toHaveCount(0);

  // Once the app is open both move on by themselves.
  await new Promise<void>((ready) => app.listen(47831, '127.0.0.1', ready));
  await expect(popup.getByRole('button', { name: 'Connect to CeeVee' })).toBeVisible();
  await popup.close();
  await welcome.bringToFront();
  await welcome.getByRole('button', { name: 'Connect to CeeVee' }).click();
  await expect(welcome.getByText('This browser is connected.')).toBeVisible();
});
