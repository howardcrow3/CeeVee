// The four-part match: plain words for each part and its score. A missing score is never shown
// as a number.
const NAMES: Record<string, string> = {
  keywords: 'Keywords',
  title: 'Title',
  qualifications: 'Qualifications',
  responsibilities: 'Responsibilities'
};

export function partName(name: string): string {
  return NAMES[name] ?? name;
}

export function scoreText(score: number | null): string {
  return score === null ? 'Not enough data' : `${score}%`;
}

export function overallText(overall: number | null): string {
  return overall === null ? 'Not enough data for an overall match yet.' : `Overall match: ${overall}%.`;
}
