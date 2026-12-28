// Packages the browser extension for the Chrome Web Store (a zip with a Chrome-clean manifest).
//   node scripts/package-extension.mjs [--out dist/ceevee-extension.zip] [--version 1.2.3.1]
// The version comes from the app (workspace Cargo.toml) so the extension and app move together. To upload to the store
// between app releases, pass a fourth number: the store only takes a version higher than the last one.
// Firefox-only keys (browser_specific_settings, background.scripts) are dropped: Chrome warns on them.
import { readFileSync, writeFileSync, mkdirSync, readdirSync, statSync, mkdtempSync, rmSync, copyFileSync } from 'node:fs';
import { join, dirname } from 'node:path';
import { tmpdir } from 'node:os';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { readCargoVersion } from './bump-version.mjs';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');

export function chromeManifest(manifest, version) {
  const m = JSON.parse(JSON.stringify(manifest));
  delete m.browser_specific_settings;
  if (m.background) delete m.background.scripts;
  if (version) m.version = version;
  return m;
}

/** A Web Store version is 1 to 4 dot-separated integers, so "1.2.3-beta.1" becomes "1.2.3". */
export function storeVersion(v) {
  const core = v.split(/[-+]/)[0];
  if (!/^\d+(\.\d+){0,3}$/.test(core)) throw new Error(`not a usable extension version: ${v}`);
  return core;
}

function copyTree(from, to) {
  mkdirSync(to, { recursive: true });
  for (const name of readdirSync(from)) {
    if (name === 'test' || name === 'store' || name.startsWith('.')) continue;
    const src = join(from, name);
    if (statSync(src).isDirectory()) copyTree(src, join(to, name));
    else copyFileSync(src, join(to, name));
  }
}

function main(argv) {
  const option = (name) => (argv.includes(name) ? argv[argv.indexOf(name) + 1] : undefined);
  const out = option('--out') ?? join(root, 'dist', 'ceevee-extension.zip');
  const version = storeVersion(option('--version') ?? readCargoVersion(readFileSync(join(root, 'Cargo.toml'), 'utf8')));
  const stage = mkdtempSync(join(tmpdir(), 'ceevee-ext-'));
  try {
    copyTree(join(root, 'extension'), stage);
    const manifest = chromeManifest(JSON.parse(readFileSync(join(root, 'extension', 'manifest.json'), 'utf8')), version);
    writeFileSync(join(stage, 'manifest.json'), JSON.stringify(manifest, null, 2) + '\n');
    mkdirSync(dirname(out), { recursive: true });
    rmSync(out, { force: true });
    execFileSync('zip', ['-r', '-X', out, '.'], { cwd: stage, stdio: 'inherit' });
    console.log(`wrote ${out} (version ${version})`);
  } finally {
    rmSync(stage, { recursive: true, force: true });
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) main(process.argv);
