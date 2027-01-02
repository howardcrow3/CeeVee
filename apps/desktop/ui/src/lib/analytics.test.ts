import { describe, expect, it } from 'vitest';
import { shouldAsk, sentSummary, whyLine } from './analytics';

const v = (consent: string) => ({ consent, available: true });

describe('analytics', () => {
  it('asks to accept the terms until they are accepted', () => {
    expect(shouldAsk(null)).toBe(false);
    expect(shouldAsk(v('unset'))).toBe(true);
    expect(shouldAsk(v('granted'))).toBe(false);
  });
  it('promises no personal content and says it is always on', () => {
    expect(sentSummary).toContain('Never your resume');
    expect(sentSummary).toContain('anything that identifies you');
    expect(whyLine).toContain('cannot be turned off');
  });
});
