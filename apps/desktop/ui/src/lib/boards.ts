/** Say what a search found in one plain sentence. */
export function searchSummary(r: {
  boards_ok: number;
  new: number;
  filtered?: number;
  failures: string[];
}): string {
  const found = r.new === 1 ? '1 new job' : `${r.new} new jobs`;
  const boards = r.boards_ok === 1 ? '1 company' : `${r.boards_ok} companies`;
  const failed = r.failures.length ? ` ${r.failures.length} could not be read.` : '';
  const skipped = r.filtered ? ` Left out ${r.filtered} that fit none of your job types.` : '';
  return `Found ${found} at ${boards}.${skipped}${failed}`;
}
