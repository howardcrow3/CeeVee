import { describe, expect, it } from 'vitest';
import { addedMessage, captureNote, boardLine, boardSystems, isLink, needsLookup } from './companies';

describe('companies', () => {
  it('tells links from names', () => {
    expect(isLink('https://jobs.lever.co/acme')).toBe(true);
    expect(isLink('jobs.lever.co/acme')).toBe(true);
    expect(isLink('Acme Inc.')).toBe(false);
    expect(isLink('Stripe')).toBe(false);
  });
  it('describes the board in plain words', () => {
    expect(boardLine({ board: 'Ashby', note: null })).toBe('Reads its Ashby job board');
    expect(boardLine({ board: null, note: null })).toBe('No job board found yet');
    expect(boardLine({ board: null, note: 'Try a link.' })).toBe('Try a link.');
  });
  it('says what happened after adding', () => {
    expect(addedMessage({ name: 'Ramp', board: 'Ashby', note: null })).toBe('Watching Ramp. Found its Ashby job board.');
    expect(addedMessage({ name: 'Acme', board: null, note: 'No luck.' })).toBe('Watching Acme. No luck.');
  });
  it('looks up boards only when one is missing', () => {
    expect(needsLookup([])).toBe(false);
    expect(needsLookup([{ board: 'Lever' }])).toBe(false);
    expect(needsLookup([{ board: 'Lever' }, { board: null }])).toBe(true);
  });
  it('points a no-feed careers page at the extension', () => {
    expect(captureNote({ board: null, capture_url: null })).toBeNull();
    expect(captureNote({ board: 'Lever', capture_url: 'https://x.icims.com' })).toBeNull();
    expect(captureNote({ capture_url: 'https://x.icims.com/jobs', capture_system: 'iCIMS' })).toContain('iCIMS has no public job feed');
    expect(captureNote({ capture_url: 'https://workforcenow.adp.com/x', capture_system: 'ADP' })).toContain('cannot capture its list yet');
  });
  it('lists every supported system', () => {
    expect(boardSystems.map((b) => b.name)).toEqual([
      'Greenhouse', 'Lever', 'Ashby', 'Workday', 'SmartRecruiters', 'Workable',
      'Recruitee', 'BambooHR', 'Breezy', 'Pinpoint', 'Rippling', 'Teamtailor', 'Personio', 'Gem', 'Oracle Recruiting'
    ]);
    expect(boardSystems.every((b) => b.ready)).toBe(true);
  });
});
