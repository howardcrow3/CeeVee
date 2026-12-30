import { test } from 'node:test';
import assert from 'node:assert/strict';
import { client, compareVersions, decide, submit } from './webstore-publish.mjs';

const rev = (state, crxVersion) => ({ state, distributionChannels: [{ deployPercentage: 100, crxVersion }] });
const live = (v) => ({ publishedItemRevisionStatus: rev('PUBLISHED', v) });
const changed = { unchangedSince: () => false };
const same = { unchangedSince: () => true };

test('versions compare as numbers, with an optional fourth', () => {
  assert.ok(compareVersions('0.2.10', '0.2.9') > 0);
  assert.ok(compareVersions('0.2.17.1', '0.2.17') > 0);
  assert.equal(compareVersions('0.2.17', '0.2.17.0'), 0);
});

test('a changed extension is submitted; an unchanged or already live one is not', () => {
  assert.equal(decide(live('0.2.19'), '0.2.22', changed).action, 'submit');
  assert.equal(decide(live('0.2.19'), '0.2.22', same).action, 'skip');
  assert.equal(decide(live('0.2.22'), '0.2.22', changed).action, 'skip');
});

test('a version in review is replaced only by a newer, changed one', () => {
  const s = { ...live('0.2.19'), submittedItemRevisionStatus: rev('PENDING_REVIEW', '0.2.21') };
  assert.deepEqual([decide(s, '0.2.22', changed).action, decide(s, '0.2.22', changed).cancelFirst], ['submit', true]);
  assert.equal(decide(s, '0.2.21', changed).action, 'skip');
  // Unchanged is judged against the version in review, not the live one.
  assert.equal(decide(s, '0.2.22', { unchangedSince: (v) => v === '0.2.21' }).action, 'skip');
});

test('after a rejection it stops until a person says to go on', () => {
  const s = { ...live('0.2.19'), submittedItemRevisionStatus: rev('REJECTED', '0.2.21') };
  assert.equal(decide(s, '0.2.22', changed).action, 'stop');
  assert.equal(decide(s, '0.2.22', { ...changed, afterRejection: true }).action, 'submit');
  assert.equal(decide({ ...live('0.2.19'), takenDown: true }, '0.2.22', { ...changed, afterRejection: true }).action, 'stop');
});

/** A pretend store that answers each call from `answers` and records what was asked. */
function fakeStore(answers) {
  const calls = [];
  const fetch = async (url, init) => {
    const verb = url.split(':').pop();
    calls.push({ verb, url, ...init });
    const next = answers[verb];
    const body = Array.isArray(next) ? next.shift() : (next ?? {});
    return { ok: !body.fail, status: body.fail ?? 200, text: async () => JSON.stringify(body) };
  };
  return { calls, store: client({ publisherId: 'pub', itemId: 'item', token: 'tok', fetch }) };
}
const opts = { zip: Buffer.from('zip'), version: '0.2.22', ...changed, log: () => {}, wait: async () => {} };

test('uploads, waits for processing, then submits for review', async () => {
  const { calls, store } = fakeStore({
    fetchStatus: [live('0.2.19'), { lastAsyncUploadState: 'IN_PROGRESS' }, { lastAsyncUploadState: 'SUCCEEDED' }],
    upload: { uploadState: 'IN_PROGRESS' },
    publish: { state: 'PENDING_REVIEW' }
  });
  assert.equal((await submit(store, opts)).state, 'PENDING_REVIEW');
  assert.deepEqual(calls.map((c) => c.verb), ['fetchStatus', 'upload', 'fetchStatus', 'fetchStatus', 'publish']);
  assert.equal(calls[1].url, 'https://chromewebstore.googleapis.com/upload/v2/publishers/pub/items/item:upload');
  assert.equal(calls[1].headers.Authorization, 'Bearer tok');
});

test('a failed upload or a refusal is never submitted', async () => {
  const failed = fakeStore({ fetchStatus: live('0.2.19'), upload: { uploadState: 'FAILED' } });
  await assert.rejects(submit(failed.store, opts), /did not finish: FAILED/);
  const refused = fakeStore({ fetchStatus: live('0.2.19'), upload: { fail: 403 } });
  await assert.rejects(submit(refused.store, opts), /said 403 to upload/);
  for (const f of [failed, refused]) assert.ok(!f.calls.some((c) => c.verb === 'publish'));
});
