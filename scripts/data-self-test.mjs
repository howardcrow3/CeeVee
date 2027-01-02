// Runs the debug build of the app through a restore and a delete, with the restarts between them
// (apps/desktop/src-tauri/src/self_test.rs), and waits for it to say how that went. CI only: it
// deletes CeeVee's data on the computer it runs on.
import { spawn } from 'node:child_process';
import { mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';

if (!process.env.CI) {
  console.error("This deletes CeeVee's data on this computer, so it only runs in CI.");
  process.exit(1);
}
const file = join(mkdtempSync(join(tmpdir(), 'ceevee-self-test-')), 'step');
writeFileSync(file, 'start');
const exe = resolve('target/debug', process.platform === 'win32' ? 'ceevee-desktop.exe' : 'ceevee-desktop');
const app = spawn(exe, [], { env: { ...process.env, CEEVEE_DATA_SELF_TEST: file }, stdio: 'inherit' });
app.on('error', (e) => {
  console.error(`could not start the app: ${e.message}`);
  process.exit(1);
});

let last = '';
for (let i = 0; i < 180; i++) {
  await sleep(1000);
  const now = readFileSync(file, 'utf8').trim();
  if (now && now !== last) console.log(`step: ${now}`);
  last = now || last;
  if (last === 'ok') process.exit(0);
  if (last.startsWith('failed')) process.exit(1);
}
console.error(`stopped at "${last}" after 3 minutes`);
process.exit(1);
