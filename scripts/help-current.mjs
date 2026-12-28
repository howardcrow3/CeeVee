// Fails when a branch changes something a person sees and no help article, unless a commit says why.
// Usage: node scripts/help-current.mjs origin/main
import { execFileSync } from 'node:child_process';
import { pathToFileURL } from 'node:url';

/** What a person sees: pages, components, the tray menu and the extension. Tests and vendored files do not count. */
const SCREENS = [
  /^apps\/desktop\/ui\/src\/(routes|lib\/components)\/.*\.svelte$/,
  /^apps\/desktop\/src-tauri\/src\/tray\.rs$/,
  /^extension\/[^/]+\.(js|html)$/
];

/** The problem to print, or null when help is current. */
export function helpProblem(files, messages) {
  const screens = files.filter((f) => SCREENS.some((r) => r.test(f)));
  if (!screens.length || files.some((f) => /^docs\/help\/(?!README).+\.md$/.test(f))) return null;
  if (/^Help: not needed, \S.{3,}$/m.test(messages)) return null;
  return [
    'These screens changed, but no help article did:',
    ...screens.map((f) => `  ${f}`),
    'Update the article (docs/help/coverage.json says which), or add a line to a commit message:',
    '  Help: not needed, <why>'
  ].join('\n');
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const base = process.argv[2] ?? 'origin/main';
  const git = (...a) => execFileSync('git', a, { encoding: 'utf8' });
  const problem = helpProblem(git('diff', '--name-only', `${base}...HEAD`).split('\n').filter(Boolean), git('log', '--format=%B', `${base}..HEAD`));
  if (problem) {
    console.error(problem);
    process.exit(1);
  }
  console.log('Help is current.');
}
