import { describe, expect, it } from 'vitest';
import { overallText, partName, scoreText } from './match';

describe('match text', () => {
  it('never shows a number when there is no data', () => {
    expect(scoreText(null)).toBe('Not enough data');
    expect(scoreText(0)).toBe('0%');
    expect(scoreText(85)).toBe('85%');
  });
  it('names the parts', () => {
    expect(partName('responsibilities')).toBe('Responsibilities');
    expect(partName('other')).toBe('other');
  });
  it('says so when there is no overall figure', () => {
    expect(overallText(null)).toContain('Not enough data');
    expect(overallText(72)).toBe('Overall match: 72%.');
  });
});
