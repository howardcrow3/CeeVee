import { describe, expect, it } from 'vitest';
import { bestMatches, homeTiles, pipelineLine } from './home';
import type { ChatContext } from './chat';

const c: ChatContext = {
  jobs: [
    { id: 1, title: 'A', company: 'X', score: 90, state: 'new' },
    { id: 2, title: 'B', company: 'Y', score: 40, state: 'new' },
    { id: 3, title: 'C', company: 'Z', score: 75, state: 'saved' }
  ],
  applications: [
    { id: 4, title: 'P', company: 'Q', status: 'interview' },
    { id: 5, title: 'R', company: 'S', status: 'rejected' }
  ],
  jobTypes: [{ name: 'Design', active: true }, { name: 'Old', active: false }],
  waiting: 2
};

describe('home', () => {
  it('counts new jobs, active applications, waiting items and active job types', () => {
    const t = Object.fromEntries(homeTiles(c, () => {}).map((x) => [x.key, x.value]));
    expect(t).toEqual({ jobs: '2', apps: '1', waiting: '2', types: '1' });
  });
  it('puts the best score first', () => {
    expect(bestMatches(c, 2).map((j) => j.title)).toEqual(['A', 'C']);
  });
  it('words the pipeline in order of appearance', () => {
    expect(pipelineLine(c)).toBe('1 interview, 1 rejected');
  });
  it('uses only one inverse tile', () => {
    expect(homeTiles(c, () => {}).filter((x) => x.inverse)).toHaveLength(1);
  });
});
