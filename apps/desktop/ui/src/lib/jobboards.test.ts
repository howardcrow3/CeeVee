import { describe, expect, it } from 'vitest';
import { addLabel, methodLine, resultTitle } from './jobboards';

describe('job boards', () => {
  it('says how each site is followed', () => {
    expect(methodLine('email_alert')).toBe('Read from its job alert emails');
    expect(methodLine('direct')).toBe('Read directly on every search');
    expect(methodLine('unsupported')).toBe('Cannot be followed yet');
  });
  it('titles the result, and says nothing when the site cannot be followed', () => {
    expect(resultTitle({ method: 'email_alert', name: 'Indeed' })).toBe('Indeed: read from its job alert emails');
    expect(resultTitle({ method: 'unsupported', name: 'dice.com' })).toBeNull();
  });
  it('labels the button', () => {
    expect(addLabel(true)).toBe('Checking the site…');
    expect(addLabel(false)).toBe('Add a job board');
  });
});
