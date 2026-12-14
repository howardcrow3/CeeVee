/** Helpers for "Add a job board" on the Companies page. */

/** The line under a followed site: how CeeVee follows it. */
export function methodLine(method: string): string {
  switch (method) {
    case 'direct':
      return 'Read directly on every search';
    case 'feed':
      return 'Read from its open feed';
    case 'email_alert':
      return 'Read from its job alert emails';
    case 'extension':
      return 'Captured by the browser extension as you browse';
    default:
      return 'Cannot be followed yet';
  }
}

/** The label on the result card, or null when the site cannot be followed. */
export function resultTitle(r: { method: string; name: string }): string | null {
  return r.method === 'unsupported' ? null : `${r.name}: ${methodLine(r.method).toLowerCase()}`;
}

/** The button's label while it works, and when it is ready. */
export function addLabel(busy: boolean): string {
  return busy ? 'Checking the site…' : 'Add a job board';
}
