import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';

const L = createRequire(import.meta.url)('../lib.js');

test('labels are tidied', () => {
  assert.equal(L.cleanLabel('  First   name *  '), 'First name');
  assert.equal(L.cleanLabel('Email (required)'), 'Email');
  assert.equal(L.cleanLabel(null), '');
});

test('the best label wins', () => {
  assert.equal(L.pickLabel({ labelText: 'Phone', placeholder: 'x' }), 'Phone');
  assert.equal(L.pickLabel({ labelText: ' ', ariaLabel: 'Your name', name: 'n' }), 'Your name');
  assert.equal(L.pickLabel({ name: 'first_name' }), 'First name'); // a field name is turned into words
  assert.equal(L.pickLabel({}), '');
});

test('only ordinary controls are read', () => {
  assert.equal(L.controlKind('INPUT', 'email'), 'text');
  assert.equal(L.controlKind('input', undefined), 'text');
  assert.equal(L.controlKind('input', 'file'), 'file');
  assert.equal(L.controlKind('input', 'checkbox'), 'checkbox');
  assert.equal(L.controlKind('textarea', null), 'textarea');
  assert.equal(L.controlKind('select', null), 'select');
  for (const t of ['hidden', 'submit', 'button', 'radio', 'password', 'image']) {
    assert.equal(L.controlKind('input', t), null, t);
  }
  assert.equal(L.controlKind('div', null), null);
});

test('the summary line counts what matters', () => {
  const list = [
    { state: 'needs_you' },
    { state: 'check_this' },
    { state: 'left_blank' },
    { state: 'filled' },
    { state: 'filled' }
  ];
  assert.equal(L.summaryText(list, false), '3 filled, 1 needs you, 1 to check, 1 left blank.');
  assert.equal(L.summaryText([{ state: 'filled' }], true), '1 filled. Ready for you to review and submit.');
  assert.equal(L.summaryText([], false), 'Nothing to fill on this page.');
});

test('the app is looked for on ten ports', () => {
  const p = L.candidatePorts();
  assert.equal(p.length, 10);
  assert.equal(p[0], 47831);
  assert.equal(p[9], 47840);
});

test('the background script looks on the same ports as the app and the helpers', async () => {
  const { readFile } = await import('node:fs/promises');
  const src = await readFile(new URL('../background.js', import.meta.url), 'utf8');
  assert.match(src, /const FIRST_PORT = 47831;/);
  assert.match(src, /const PORT_COUNT = 10;/);
  const rust = await readFile(new URL('../../crates/ceevee-bridge/src/server.rs', import.meta.url), 'utf8');
  assert.match(rust, /pub const FIRST_PORT: u16 = 47831;/);
  assert.match(rust, /pub const PORT_COUNT: u16 = 10;/);
});

test('the manifest asks only for the job sites and this computer', async () => {
  const { readFile } = await import('node:fs/promises');
  const m = JSON.parse(await readFile(new URL('../manifest.json', import.meta.url), 'utf8'));
  assert.deepEqual(m.permissions, ['storage']);
  assert.deepEqual(m.host_permissions, ['http://127.0.0.1/*', 'http://localhost/*']);
  for (const pattern of m.content_scripts[0].matches) assert.match(pattern, /^https:\/\//);
});

test('a field with no visible label still gets words, never a blank', () => {
  assert.equal(L.pickLabel({ name: 'first_name' }), 'First name');
  assert.equal(L.pickLabel({ id: 'authorizedToWork' }), 'Authorized to work');
  assert.equal(L.pickLabel({ name: 'a1b2c3', id: '123' }), '');
  assert.equal(L.pickLabel({ nearby: 'Are you legally authorized to work?', name: 'q_9' }), 'Are you legally authorized to work?');
  assert.equal(L.displayLabel('', 'text'), 'Unlabeled field');
  assert.equal(L.displayLabel('  ', 'file'), 'File upload');
  assert.equal(L.displayLabel('City *', 'text'), 'City');
});

test('job cards become listings with a plain address, or nothing', () => {
  const li = L.buildListing('linkedin', { id: '3912345678', title: 'Data Analyst Data Analyst', company: ' Acme ', location: 'Austin, TX' });
  assert.deepEqual(li, { title: 'Data Analyst', company: 'Acme', location: 'Austin, TX', url: 'https://www.linkedin.com/jobs/view/3912345678' });
  const ind = L.buildListing('indeed', { id: 'A1B2C3D4E5F60718', title: 'Nurse', company: 'Mercy', location: '' });
  assert.equal(ind.url, 'https://www.indeed.com/viewjob?jk=a1b2c3d4e5f60718');
  assert.equal(ind.location, null);
  assert.equal(L.buildListing('linkedin', { id: 'abc', title: 'x', company: 'y' }), null);
  assert.equal(L.buildListing('indeed', { id: 'a1b2c3d4', title: '', company: 'y' }), null);
  assert.equal(L.buildListing('dice', { id: '3912345678', title: 'x', company: 'y' }), null);
});

test('only Indeed and LinkedIn pages are captured', () => {
  assert.equal(L.siteOf('www.indeed.com'), 'indeed');
  assert.equal(L.siteOf('www.linkedin.com'), 'linkedin');
  assert.equal(L.siteOf('indeed.com.evil.example'), null);
  assert.equal(L.siteOf('notlinkedin.com'), null);
});

test('careers pages on systems without a feed give listings only for single-job links', () => {
  const ok = L.buildListing('careers', { url: 'https://careers-acme.icims.com/jobs/1234/staff-nurse/job?x=1#top', title: ' Staff Nurse ', company: 'Acme', location: 'Austin' });
  assert.equal(ok.url, 'https://careers-acme.icims.com/jobs/1234/staff-nurse/job?x=1');
  assert.equal(ok.title, 'Staff Nurse');
  assert.equal(L.buildListing('careers', { url: 'https://careers-acme.icims.com/jobs/search', title: 'Search', company: 'Acme' }), null);
  assert.equal(L.buildListing('careers', { url: 'https://evil.example/jobs/1234/x/job', title: 'Nurse', company: 'Acme' }), null);
  assert.equal(L.buildListing('careers', { url: 'https://careers-acme.icims.com/jobs/1234/x/job', title: 'Apply now', company: 'Acme' }), null);
});

test('careers hosts are recognised, and a company is read from the host when it can be', () => {
  assert.equal(L.siteOf('careers-acme.icims.com'), 'careers');
  assert.equal(L.siteOf('recruiting.paylocity.com'), 'careers');
  assert.equal(L.siteOf('icims.com.evil.example'), null);
  assert.equal(L.companyFromHost('careers-acme.icims.com'), 'Acme');
  assert.equal(L.companyFromHost('acme.applytojob.com'), 'Acme');
  assert.equal(L.companyFromHost('recruiting.paylocity.com'), '');
});

test('an iCIMS link inside its iframe loses the iframe marker', () => {
  const l = L.buildListing('careers', { url: 'https://careers-quest.icims.com/jobs/13894/principal-account-executive/job?in_iframe=1', title: 'Principal Account Executive', company: 'Quest' });
  assert.equal(l.url, 'https://careers-quest.icims.com/jobs/13894/principal-account-executive/job');
});

test('a UKG job link is kept and an ADP list row (no link) is not', () => {
  const u = L.buildListing('careers', { url: 'https://recruiting.ultipro.com/ABC1000XYZ/JobBoard/e3674ed3-2699-442b-aa28-c0b8436281b9/OpportunityDetail?opportunityId=11111111-2222-3333-4444-555555555555', title: 'Cashier', company: 'Acme' });
  assert.ok(u && u.url.includes('OpportunityDetail'));
  assert.equal(L.buildListing('careers', { url: 'https://workforcenow.adp.com/mascsr/default/mdf/recruitment/recruitment.html#', title: 'Cashier', company: 'Acme' }), null);
});

test('candidate portal pop-ups are read from the dialog only', () => {
  assert.equal(L.needsDialog('my.greenhouse.io'), true);
  assert.equal(L.needsDialog('MY.GREENHOUSE.IO'), true);
  assert.equal(L.needsDialog('boards.greenhouse.io'), false);
  assert.equal(L.needsDialog('my.greenhouse.io.evil.com'), false);
});

test('dropdown choices match ignoring case and spacing', () => {
  const opts = ['Select...', 'Yes', 'No', 'US  Citizen'];
  assert.equal(L.matchOption(opts, ' yes '), 'Yes');
  assert.equal(L.matchOption(opts, 'us citizen'), 'US  Citizen');
  assert.equal(L.matchOption(opts, 'Maybe'), null);
  assert.equal(L.matchOption(opts, ''), null);
});

test('the manifest covers the Greenhouse candidate portal and EU boards', async () => {
  const { readFileSync } = await import('node:fs');
  const m = JSON.parse(readFileSync(new URL('../manifest.json', import.meta.url), 'utf8'));
  const first = m.content_scripts[0].matches;
  for (const u of ['https://my.greenhouse.io/*', 'https://boards.eu.greenhouse.io/*', 'https://job-boards.eu.greenhouse.io/*']) {
    assert.ok(first.includes(u), u);
  }
});
