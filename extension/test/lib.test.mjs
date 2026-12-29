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
  // activeTab and scripting reach only the page in front of the person, only when they press the toolbar button.
  assert.deepEqual(m.permissions, ['storage', 'activeTab', 'scripting']);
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

test('pages that hold more than forms need an application on them', () => {
  assert.equal(L.isFormHost('jobs.eu.lever.co'), true);
  assert.equal(L.isFormHost('acme.wd5.myworkdayjobs.com'), true);
  for (const h of ['my.greenhouse.io', 'jobs.workable.com', 'www.dice.com', 'jobs.lever.co.evil.com']) assert.equal(L.isFormHost(h), false, h);
  const text = (...labels) => labels.map((label) => ({ label, kind: 'text' }));
  assert.equal(L.looksLikeApplication(text('First name', 'Last name', 'Email', 'Phone')), true);
  assert.equal(L.looksLikeApplication([...text('LinkedIn Profile'), { label: 'Resume', kind: 'file' }]), true);
  assert.equal(L.looksLikeApplication(text('Job title, skill or company', 'Location', 'Email me jobs like this')), false);
  assert.equal(L.looksLikeApplication(text('First name', 'Last name')), false);
  assert.equal(L.looksLikeApplication(text('Company name', 'Search')), false);
});

test('LinkedIn is read only on its Jobs pages', () => {
  assert.equal(L.isCapturePage('linkedin', '/jobs/search/'), true);
  assert.equal(L.isCapturePage('linkedin', '/feed/'), false);
  assert.equal(L.isCapturePage('linkedin', '/jobsearch'), false);
  assert.equal(L.isCapturePage('careers', '/'), true);
});

test('a field the page refused goes back to the person', () => {
  const list = [{ label: 'City', state: 'filled' }, { label: 'Email', state: 'filled' }];
  assert.deepEqual(L.markFailed(list, ['City']).map((i) => i.state), ['needs_you', 'filled']);
});

test('dropdown choices match ignoring case and spacing', () => {
  const opts = ['Select...', 'Yes', 'No', 'US  Citizen'];
  assert.equal(L.matchOption(opts, ' yes '), 'Yes');
  assert.equal(L.matchOption(opts, 'us citizen'), 'US  Citizen');
  assert.equal(L.matchOption(opts, 'Maybe'), null);
  assert.equal(L.matchOption(opts, ''), null);
});

/** Whether a Chrome match pattern covers an address. */
function covers(pattern, address) {
  const [, host, path] = /^https:\/\/([^/]+)(\/.*)$/.exec(pattern);
  const u = new URL(address);
  const hostOk = host.startsWith('*.') ? u.hostname === host.slice(2) || u.hostname.endsWith(host.slice(1)) : u.hostname === host;
  const re = new RegExp(`^${path.split('*').map((s) => s.replace(/[.?+^$()[\]{}|\\]/g, '\\$&')).join('.*')}$`);
  return hostOk && re.test(u.pathname + u.search);
}

test('every job board CeeVee knows has its button, on every address it uses', async () => {
  const { readFile } = await import('node:fs/promises');
  const m = JSON.parse(await readFile(new URL('../manifest.json', import.meta.url), 'utf8'));
  const [fill, capture] = m.content_scripts;
  const on = (script, url) => script.matches.some((p) => covers(p, url));
  const applications = `
    https://boards.greenhouse.io/acme/jobs/1 https://boards.greenhouse.io/embed/job_app?for=acme&token=1
    https://job-boards.greenhouse.io/acme/jobs/1 https://boards.eu.greenhouse.io/acme/jobs/1
    https://job-boards.eu.greenhouse.io/acme/jobs/1 https://my.greenhouse.io/dashboard
    https://jobs.lever.co/acme/1/apply https://jobs.eu.lever.co/acme/1/apply https://jobs.ashbyhq.com/acme/1/application
    https://acme.wd5.myworkdayjobs.com/en-US/x/job/1/apply https://wd5.myworkdaysite.com/recruiting/acme/x
    https://jobs.smartrecruiters.com/oneclick-ui/company/Acme/publication/1 https://careers.smartrecruiters.com/Acme
    https://apply.workable.com/acme/j/1/apply/ https://jobs.workable.com/search?query=x&selectedJobId=1
    https://acme.bamboohr.com/careers/1 https://acme.recruitee.com/o/x/c/new https://acme.breezy.hr/p/1/apply
    https://acme.pinpointhq.com/postings/1/applications/new https://ats.rippling.com/acme/jobs/1/apply
    https://ats.us1.rippling.com/acme/jobs/1 https://ats.eu1.rippling.com/acme/jobs/1
    https://acme.teamtailor.com/jobs/1/applications/new https://acme.jobs.personio.de/job/1 https://acme.jobs.personio.com/job/1
    https://smartapply.indeed.com/beta/indeedapply/form https://www.ziprecruiter.com/jobs/x https://www.dice.com/job-applications/1/wizard`;
  const both = `
    https://careers-acme.icims.com/jobs/1/x/job https://jobs.jobvite.com/acme/job/1/apply https://acme.taleo.net/careersection/x
    https://career5.successfactors.com/career https://career5.successfactors.eu/career https://career5.sapsf.com/career https://career5.sapsf.eu/career
    https://recruiting.ultipro.com/A/JobBoard/1 https://recruiting2.ultipro.com/A/JobBoard/1 https://recruiting.ultipro.ca/A/JobBoard/1
    https://acme.rec.pro.ukg.net/A/JobBoard/1 https://acme.applytojob.com/apply/1 https://recruiting.paylocity.com/Recruiting/Jobs/Apply/1
    https://workforcenow.adp.com/mascsr/default/mdf/recruitment/recruitment.html https://myjobs.adp.com/acme/cx https://recruiting.adp.com/srccar/public/x
    https://a.fa.us2.oraclecloud.com/hcmUI/CandidateExperience/en/sites/CX/job/1/apply`;
  const list = (s) => s.trim().split(/\s+/);
  for (const u of [...list(applications), ...list(both)]) assert.ok(on(fill, u), `fill: ${u}`);
  for (const u of [...list(both), 'https://www.indeed.com/jobs?q=x', 'https://www.linkedin.com/feed/']) {
    assert.ok(on(capture, u), `capture: ${u}`);
    assert.ok(L.siteOf(new URL(u).hostname), `site: ${u}`);
  }
  // CeeVee never fills LinkedIn's own forms, and stays off the hiring side of these systems.
  for (const u of ['https://www.linkedin.com/jobs/view/1', 'https://app.greenhouse.io/people', 'https://hire.lever.co/x']) assert.ok(!on(fill, u), u);
  assert.ok(fill.all_frames, 'company sites embed these forms in a frame');
});

test('Yes / No button pairs are questions; other button groups are not', () => {
  assert.equal(L.isYesNo([' Yes ', 'No']), true);
  assert.equal(L.isYesNo(['Yes', 'No', 'N/A']), true);
  for (const t of [['Attach', 'Dropbox'], ['Yes'], ['Bold', 'No'], []]) assert.equal(L.isYesNo(t), false, String(t));
});

test('the required mark is noticed before it is tidied away', () => {
  for (const t of ['Can you travel? *', '* Can you travel?', 'Can you travel?✱', 'Can you travel? (required)']) assert.equal(L.marksRequired(t), true, t);
  assert.equal(L.marksRequired('Can you travel?'), false);
});

test('the link to the app goes to the download and carries nothing about the person', () => {
  const u = new URL(L.getAppUrl('popup'));
  assert.equal(u.origin + u.pathname + u.hash, 'https://ceevee.jobs/#download');
  assert.deepEqual([...u.searchParams], [['utm_source', 'browser-extension'], ['utm_medium', 'popup']]);
});

test('once every job on the page is in CeeVee, the panel leads on instead of sending again', () => {
  const fresh = L.capturePanel(4, 0, '');
  assert.deepEqual([fresh.main, fresh.second], [{ act: 'send', label: 'Send 4 jobs to CeeVee' }, null]);
  const done = L.capturePanel(0, 4, '');
  assert.deepEqual([done.main, done.second], [{ act: 'review', label: 'Review them in CeeVee' }, null]);
  assert.match(done.note, /^These 4 jobs are in CeeVee\. Next: /);
  assert.equal(L.capturePanel(0, 1, '').main.label, 'Review it in CeeVee');
  // Only the new ones are offered after the person scrolls.
  const more = L.capturePanel(3, 4, '');
  assert.equal(more.main.label, 'Send 3 more jobs');
  assert.equal(more.second.act, 'review');
  assert.equal(more.note, '4 jobs on this page are already in CeeVee.');
  // The app takes 100 at a time.
  assert.equal(L.capturePanel(140, 0, '').main.label, 'Send 100 jobs to CeeVee');
  assert.equal(L.capturePanel(0, 4, 'Said').note, 'Said');
});

test('what happened to the jobs is said plainly', () => {
  assert.equal(L.sentText({ new: 4, duplicates: 0 }), '4 jobs added. Next: choose which to apply to.');
  assert.equal(L.sentText({ new: 1, duplicates: 0 }), '1 job added. Next: open it and apply.');
  assert.equal(L.sentText({ new: 3, duplicates: 1 }), '3 jobs added, 1 already in CeeVee. Next: choose which to apply to.');
  assert.equal(L.sentText({ new: 0, duplicates: 4 }), '4 jobs already in CeeVee. Next: choose which to apply to.');
  assert.equal(L.sentText({ new: 0, duplicates: 0, blocked: 2 }), '2 left out, because you blocked the company.');
  assert.equal(L.sentText({ new: 0, duplicates: 0 }), 'CeeVee could not read these jobs.');
});
