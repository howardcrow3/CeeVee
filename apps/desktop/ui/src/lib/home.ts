import type { ChatContext } from './chat';
import { statusLabel } from './applications';
import type { StatTile } from './turtlebox/TbStatTiles.svelte';

const CLOSED = new Set(['rejected', 'declined', 'withdrawn', 'closed']);

/** The four headline numbers on Home, worked out from what the chat already knows. */
export function homeTiles(c: ChatContext, go: (path: string) => void): StatTile[] {
  const fresh = c.jobs.filter((j) => j.state !== 'saved').length;
  const strong = c.jobs.filter((j) => (j.score ?? 0) >= 70).length;
  const active = c.applications.filter((a) => !CLOSED.has(a.status)).length;
  const interviewing = c.applications.filter((a) => a.status === 'interview' || a.status === 'interviewing').length;
  const types = c.jobTypes.filter((t) => t.active).length;
  return [
    { key: 'jobs', icon: 'briefcase', tone: 'accent', value: String(fresh), label: 'New jobs', note: strong ? `${strong} strong ${strong === 1 ? 'fit' : 'fits'}` : 'Matched to your job types', noteTone: strong ? 'ok' : undefined, onclick: () => go('/jobs'), action: 'Open' },
    { key: 'apps', icon: 'kanban', tone: 'info', value: String(active), label: 'Applications going', note: interviewing ? `${interviewing} interviewing` : 'None interviewing yet', onclick: () => go('/applications'), action: 'Open' },
    { key: 'waiting', icon: 'envelope', tone: 'warn', value: String(c.waiting), label: 'Waiting for you', note: c.waiting ? 'Waiting for your approval' : 'Nothing to approve', noteTone: c.waiting ? 'warn' : undefined, onclick: () => go('/inbox'), action: 'Review' },
    { key: 'types', icon: 'target', tone: 'ok', value: String(types), label: types === 1 ? 'Job type watching' : 'Job types watching', note: types ? 'Only matching jobs show' : 'Add one to start searching', inverse: true, onclick: () => go('/job-types') }
  ];
}

/** The best matches first, at most `n`. */
export function bestMatches(c: ChatContext, n = 4) {
  return [...c.jobs].filter((j) => j.state !== 'saved' || j.score != null).sort((a, b) => (b.score ?? 0) - (a.score ?? 0)).slice(0, n);
}

/** Applications as "3 applied, 1 interview" style counts, in the order the pipeline runs. */
export function pipelineLine(c: ChatContext): string {
  const counts = new Map<string, number>();
  for (const a of c.applications) counts.set(a.status, (counts.get(a.status) ?? 0) + 1);
  return [...counts].map(([s, n]) => `${n} ${statusLabel(s).toLowerCase()}`).join(', ');
}
