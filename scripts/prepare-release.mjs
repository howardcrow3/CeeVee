// Prepares a small regular release: picks the next version, sets it everywhere and moves the
// "## Unreleased" notes in CHANGELOG.md under a heading for that version.
//   node scripts/prepare-release.mjs patch        0.1.0 -> 0.1.1
//   node scripts/prepare-release.mjs minor        0.1.3 -> 0.2.0
//   node scripts/prepare-release.mjs 0.3.0        an explicit version
// Open the result as a PR and merge it, then run the Release workflow on main with that version.
import { readFileSync, writeFileSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';
import { readCargoVersion } from './bump-version.mjs';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');

export function nextVersion(current, arg) {
  const m = /^(\d+)\.(\d+)\.(\d+)/.exec(current);
  if (!m) throw new Error(`cannot read version ${current}`);
  const [maj, min, pat] = m.slice(1).map(Number);
  if (arg === 'patch') return `${maj}.${min}.${pat + 1}`;
  if (arg === 'minor') return `${maj}.${min + 1}.0`;
  if (/^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$/.test(arg)) return arg;
  throw new Error('usage: prepare-release.mjs patch|minor|X.Y.Z');
}

export function rollChangelog(text, version) {
  const marker = '## Unreleased';
  const i = text.indexOf(marker);
  if (i < 0) throw new Error('CHANGELOG.md has no "## Unreleased" section');
  const after = text.slice(i + marker.length);
  const next = after.search(/^## /m);
  const body = (next < 0 ? after : after.slice(0, next)).trim();
  if (!body) throw new Error('"## Unreleased" is empty: nothing to release');
  const rest = next < 0 ? '' : after.slice(next);
  return `${text.slice(0, i)}${marker}\n\n## ${version}\n\n${body}\n\n${rest}`.replace(/\n+$/, '\n');
}

function main() {
  const arg = process.argv[2];
  const version = nextVersion(readCargoVersion(readFileSync(join(root, 'Cargo.toml'), 'utf8')), arg ?? '');
  const cl = join(root, 'CHANGELOG.md');
  writeFileSync(cl, rollChangelog(readFileSync(cl, 'utf8'), version));
  execFileSync('node', [join(root, 'scripts/bump-version.mjs'), version], { stdio: 'inherit' });
  console.log(`Prepared ${version}. Commit, open a PR, merge, then run the Release workflow on main with version ${version}.`);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) main();
