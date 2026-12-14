// Pure helpers shared by the content script and the tests. No page access in here.
(function (root) {
  /** Tidy a label: one space between words, no trailing asterisk or "(required)". */
  function cleanLabel(s) {
    return String(s || '')
      .replace(/\s+/g, ' ')
      .replace(/\(required\)/gi, '')
      .replace(/[*✱]+\s*$/u, '')
      .trim();
  }

  /** "first_name", "questions[12]" and "firstName" read as words; ids that are only digits or hashes give nothing. */
  function humanize(s) {
    const t = String(s || '')
      .replace(/([a-z])([A-Z])/g, '$1 $2')
      .replace(/[_\-.[\]]+/g, ' ')
      .replace(/\s+/g, ' ')
      .trim();
    if (!/[a-z]{3,}/i.test(t)) return '';
    return t.charAt(0).toUpperCase() + t.slice(1).toLowerCase();
  }

  /** The first usable label out of the places a form puts it, best first. */
  function pickLabel(parts) {
    const order = ['labelText', 'ariaLabelledBy', 'ariaLabel', 'legend', 'nearby', 'placeholder', 'title'];
    for (const k of order) {
      const v = cleanLabel(parts[k]);
      if (v) return v;
    }
    return humanize(parts.name) || humanize(parts.id) || '';
  }

  /** What to show for a field that has no label at all, so a row is never blank. */
  function displayLabel(label, kind) {
    const l = cleanLabel(label);
    if (l) return l;
    return kind === 'file' ? 'File upload' : kind === 'checkbox' ? 'Checkbox' : 'Unlabeled field';
  }

  /**
   * What kind of control this is for CeeVee, or null when it is left alone: hidden fields,
   * buttons, radio buttons and anything that submits.
   */
  function controlKind(tag, type) {
    tag = String(tag || '').toLowerCase();
    type = String(type || 'text').toLowerCase();
    if (tag === 'textarea') return 'textarea';
    if (tag === 'select') return 'select';
    if (tag !== 'input') return null;
    if (type === 'file') return 'file';
    if (type === 'checkbox') return 'checkbox';
    if (['text', 'email', 'tel', 'url', 'search', 'number', ''].includes(type)) return 'text';
    return null;
  }

  /** How many of each state the checklist has, for the one-line summary. */
  function summarize(checklist) {
    const n = { filled: 0, check_this: 0, needs_you: 0, left_blank: 0 };
    for (const i of checklist || []) if (i.state in n) n[i.state] += 1;
    return n;
  }

  function summaryText(checklist, ready) {
    const n = summarize(checklist);
    const parts = [];
    if (n.filled + n.check_this > 0) parts.push(`${n.filled + n.check_this} filled`);
    if (n.needs_you > 0) parts.push(`${n.needs_you} need${n.needs_you === 1 ? 's' : ''} you`);
    if (n.check_this > 0) parts.push(`${n.check_this} to check`);
    if (n.left_blank > 0) parts.push(`${n.left_blank} left blank`);
    const line = parts.join(', ') || 'Nothing to fill on this page';
    return ready ? `${line}. Ready for you to review and submit.` : `${line}.`;
  }

  /** The addresses where the app may be listening. */
  const FIRST_PORT = 47831;
  const PORT_COUNT = 10;
  function candidatePorts() {
    return Array.from({ length: PORT_COUNT }, (_, i) => FIRST_PORT + i);
  }

  /** Text from a job card, with the "Title Title" doubling some sites add for screen readers undone. */
  function cleanText(s) {
    const t = String(s || '').replace(/\s+/g, ' ').trim();
    const half = Math.floor(t.length / 2);
    if (t.length > 4 && t.length % 2 === 1 && t[half] === ' ' && t.slice(0, half) === t.slice(half + 1)) {
      return t.slice(0, half);
    }
    return t;
  }

  /**
   * One listing from a job search page, or null when it is not a job CeeVee can use. `site` is
   * 'indeed' or 'linkedin'; `id` is the site's job id. The app checks everything again.
   */
  function buildListing(site, parts) {
    const id = String(parts.id || '').trim();
    const title = cleanText(parts.title);
    const company = cleanText(parts.company);
    if (!title || !company) return null;
    let url;
    if (site === 'linkedin' && /^\d{6,}$/.test(id)) url = `https://www.linkedin.com/jobs/view/${id}`;
    else if (site === 'indeed' && /^[0-9a-f]{8,}$/i.test(id)) url = `https://www.indeed.com/viewjob?jk=${id.toLowerCase()}`;
    else return null;
    const location = cleanText(parts.location);
    return { title: title.slice(0, 140), company: company.slice(0, 120), location: location ? location.slice(0, 120) : null, url };
  }

  /** Which site a page is on: 'indeed', 'linkedin' or null. */
  function siteOf(hostname) {
    const h = String(hostname || '').toLowerCase();
    if (h === 'indeed.com' || h.endsWith('.indeed.com')) return 'indeed';
    if (h === 'linkedin.com' || h.endsWith('.linkedin.com')) return 'linkedin';
    return null;
  }

  const lib = { cleanLabel, pickLabel, humanize, displayLabel, controlKind, summarize, summaryText, candidatePorts, cleanText, buildListing, siteOf };
  if (typeof module !== 'undefined' && module.exports) module.exports = lib;
  else root.CeeVeeLib = lib;
})(typeof globalThis !== 'undefined' ? globalThis : this);
