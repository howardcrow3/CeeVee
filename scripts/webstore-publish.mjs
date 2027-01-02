// Uploads the packaged extension to the Chrome Web Store and submits it for review (API v2).
//   node scripts/webstore-publish.mjs check
//   node scripts/webstore-publish.mjs submit --zip dist/ceevee-extension.zip --version 0.2.22 [--after-rejection]
// Needs WEBSTORE_TOKEN (a Google access token with the chromewebstore scope); IDs come from extension/store/publish.json.
// Run by .github/workflows/extension-store.yml; setup is in docs/RELEASE_SETUP.md.
// https://developer.chrome.com/docs/webstore/using-api
import { readFileSync } from 'node:fs';
import { join, dirname } from 'node:path';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const API = 'https://chromewebstore.googleapis.com';

/** Compares extension versions of 1 to 4 numbers: negative, 0 or positive. */
export function compareVersions(a, b) {
  const [x, y] = [a, b].map((v) => v.split('.').map(Number));
  for (let i = 0; i < 4; i++) {
    const d = (x[i] ?? 0) - (y[i] ?? 0);
    if (d) return d;
  }
  return 0;
}

const versionOf = (revision) => revision?.distributionChannels?.[0]?.crxVersion;

/**
 * What to do with `version`, given what the store reports. `unchangedSince(v)` says whether the extension's files are
 * the same as in version v. Returns { action: 'skip' | 'stop' | 'submit', cancelFirst?, reason }.
 */
export function decide(status, version, { unchangedSince, afterRejection = false }) {
  const live = versionOf(status.publishedItemRevisionStatus);
  const sent = status.submittedItemRevisionStatus;
  const sentVersion = versionOf(sent);
  const inReview = sent?.state === 'PENDING_REVIEW' || sent?.state === 'STAGED';

  if (status.takenDown) return { action: 'stop', reason: 'Google has taken the extension down. See the email from the Chrome Web Store.' };
  if (sent?.state === 'REJECTED' && !afterRejection) {
    // Sending the same problem again counts against the account, and the cause is often the listing, which only a person can edit.
    return { action: 'stop', reason: `Google rejected ${sentVersion ?? 'the last version'}. Fix what their email names, then run this workflow by hand with "after rejection" ticked.` };
  }
  if (live && compareVersions(version, live) <= 0) return { action: 'skip', reason: `${live} is already live in the store.` };
  if (inReview && sentVersion && compareVersions(version, sentVersion) <= 0) return { action: 'skip', reason: `${sentVersion} is already with Google.` };

  const newest = inReview ? sentVersion : live;
  if (newest && unchangedSince(newest)) return { action: 'skip', reason: `The extension has not changed since ${newest}.` };
  return inReview
    ? { action: 'submit', cancelFirst: true, reason: `Replaces ${sentVersion ?? 'the version'} still in review.` }
    : { action: 'submit', reason: live ? `Updates ${live}.` : 'Nothing is live yet.' };
}

export function client({ publisherId, itemId, token, fetch = globalThis.fetch }) {
  const name = `publishers/${publisherId}/items/${itemId}`;
  const call = async (method, url, body, headers = {}) => {
    const res = await fetch(url, { method, body, headers: { Authorization: `Bearer ${token}`, ...headers } });
    const text = await res.text();
    if (!res.ok) throw new Error(`Chrome Web Store said ${res.status} to ${url.split(':').pop()}: ${text}`);
    return text ? JSON.parse(text) : {};
  };
  const json = { 'Content-Type': 'application/json' };
  return {
    status: () => call('GET', `${API}/v2/${name}:fetchStatus`),
    cancel: () => call('POST', `${API}/v2/${name}:cancelSubmission`),
    upload: (zip) => call('POST', `${API}/upload/v2/${name}:upload`, zip, { 'Content-Type': 'application/zip' }),
    publish: () => call('POST', `${API}/v2/${name}:publish`, JSON.stringify({ publishType: 'DEFAULT_PUBLISH' }), json)
  };
}

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

export async function submit(store, { zip, version, unchangedSince, afterRejection, log = console.log, wait = sleep, tries = 60 }) {
  const plan = decide(await store.status(), version, { unchangedSince, afterRejection });
  log(plan.reason);
  if (plan.action === 'stop') throw new Error(plan.reason);
  if (plan.action === 'skip') return plan;

  if (plan.cancelFirst) await store.cancel();
  let state = (await store.upload(zip)).uploadState;
  for (let i = 0; state === 'IN_PROGRESS' && i < tries; i++) {
    await wait(5000);
    state = (await store.status()).lastAsyncUploadState;
  }
  if (state !== 'SUCCEEDED') throw new Error(`The upload did not finish: ${state}`);
  log(`Uploaded ${version}.`);

  const result = await store.publish();
  for (const w of result.warningInfo?.warnings ?? []) log(`::warning::Chrome Web Store: ${w.reason}: ${w.description}`);
  if (!['PENDING_REVIEW', 'PUBLISHED'].includes(result.state)) throw new Error(`Submitting ended in an unexpected state: ${result.state}`);
  log(`Submitted ${version}: ${result.state}.`);
  return { ...plan, state: result.state };
}

/** True when `paths` are the same now as in the release tagged for `version`. A version with no tag counts as changed. */
function sameAsTag(version, paths) {
  const git = (...args) => execFileSync('git', args, { cwd: root, stdio: 'ignore' });
  try {
    git('rev-parse', '--verify', `refs/tags/v${version}`);
    git('diff', '--quiet', `v${version}`, '--', ...paths);
    return true;
  } catch {
    return false;
  }
}

async function main([command, ...argv]) {
  const option = (name) => (argv.includes(name) ? argv[argv.indexOf(name) + 1] : undefined);
  const config = JSON.parse(readFileSync(join(root, 'extension', 'store', 'publish.json'), 'utf8'));
  const token = process.env.WEBSTORE_TOKEN;
  if (!token) throw new Error('WEBSTORE_TOKEN is not set');
  const store = client({ ...config, token });

  if (command === 'check') return console.log(JSON.stringify(await store.status(), null, 2));
  if (command !== 'submit') throw new Error('say check or submit');

  const done = await submit(store, {
    zip: readFileSync(option('--zip')),
    version: option('--version'),
    afterRejection: argv.includes('--after-rejection'),
    unchangedSince: (v) => sameAsTag(v, ['extension', ':!extension/test', ':!extension/store'])
  });
  const live = versionOf((await store.status()).publishedItemRevisionStatus);
  if (done.action === 'submit' && live && !sameAsTag(live, ['extension/store/LISTING.md'])) {
    console.log('::warning::extension/store/LISTING.md may have changed since the live version. Google has no way to send listing text, so paste it into the developer dashboard by hand.');
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  main(process.argv.slice(2)).catch((e) => {
    console.log(`::error::${e.message.replace(/\n/g, ' ')}`);
    process.exit(1);
  });
}
