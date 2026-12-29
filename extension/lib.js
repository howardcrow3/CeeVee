// Pure helpers shared by the content script and the tests. No page access in here.
(function (root) {
  /** Tidy a label: one space between words, no trailing asterisk or "(required)". */
  function cleanLabel(s) {
    return String(s || '')
      .replace(/\s+/g, ' ')
      .replace(/\((required|optional)\)/gi, '')
      .replace(/^\s*[*✱]+/u, '')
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
   * buttons and anything that submits. Radio buttons are read as one question per set instead.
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
    if (site === 'careers') {
      // A careers page on a job system without a public feed: the link itself says it is one job.
      // iCIMS shows its list in an iframe and tags every link with in_iframe=1; the plain address is the job.
      const href = String(parts.url || '').split('#')[0].replace(/([?&])in_iframe=1&?/i, '$1').replace(/[?&]$/, '');
      if (!JOB_LINKS.some((re) => re.test(href)) || NOT_A_TITLE.test(title)) return null;
      url = href;
    } else if (site === 'linkedin' && /^\d{6,}$/.test(id)) url = `https://www.linkedin.com/jobs/view/${id}`;
    else if (site === 'indeed' && /^[0-9a-f]{8,}$/i.test(id)) url = `https://www.indeed.com/viewjob?jk=${id.toLowerCase()}`;
    else return null;
    const location = cleanText(parts.location);
    return { title: title.slice(0, 140), company: company.slice(0, 120), location: location ? location.slice(0, 120) : null, url };
  }

  /** Links to a single job on the job systems that have no public feed. The app checks them again. */
  const JOB_LINKS = [
    /^https:\/\/[^/]*\.icims\.com\/jobs\/\d{3,}\//i,
    /^https:\/\/jobs\.jobvite\.com\/[^/]+\/job\/[\w-]+/i,
    /^https:\/\/[^/]*\.taleo\.net\/.*jobdetail\.ftl\?.*\bjob=/i,
    /^https:\/\/[^/]*\.(successfactors|sapsf)\.(com|eu)\/.*career_job_req_id=/i,
    /^https:\/\/(recruiting2?\.ultipro\.(com|ca)|[^/]*\.rec\.pro\.ukg\.net)\/.*opportunitydetail.*opportunityid=/i,
    /^https:\/\/[^/]*\.applytojob\.com\/apply\/[\w-]+/i,
    /^https:\/\/recruiting\.paylocity\.com\/recruiting\/jobs\/details\/\d+/i,
    /^https:\/\/(workforcenow|myjobs|recruiting)\.adp\.com\/.*(jobid|reqid)=/i,
    /^https:\/\/[^/]*\.oraclecloud\.com\/hcmUI\/CandidateExperience\/.*\/job\/\d+/i
  ];
  const NOT_A_TITLE = /^(apply( now)?|view( job)?|learn more|details|read more|share|save|email|print)$/i;

  /** A company name from a careers page address such as careers-acme.icims.com, or ''. */
  function companyFromHost(hostname) {
    const first = String(hostname || '').toLowerCase().split('.')[0] || '';
    const name = first.replace(/^(careers|jobs|career|recruiting|apply)[-_]/, '').replace(/[-_]?(careers|jobs)$/, '');
    if (!name || ['careers', 'jobs', 'recruiting', 'apply', 'www', 'workforcenow', 'myjobs'].includes(name)) return '';
    return name.charAt(0).toUpperCase() + name.slice(1);
  }

  /** Which site a page is on: 'indeed', 'linkedin' or null. */
  function siteOf(hostname) {
    const h = String(hostname || '').toLowerCase();
    if (h === 'indeed.com' || h.endsWith('.indeed.com')) return 'indeed';
    if (h === 'linkedin.com' || h.endsWith('.linkedin.com')) return 'linkedin';
    const careers = ['icims.com', 'jobvite.com', 'taleo.net', 'successfactors.com', 'successfactors.eu', 'sapsf.com', 'sapsf.eu', 'ultipro.com', 'ultipro.ca', 'ukg.net', 'applytojob.com', 'paylocity.com', 'adp.com', 'oraclecloud.com'];
    if (careers.some((d) => h === d || h.endsWith('.' + d))) return 'careers';
    return null;
  }

  /**
   * Hosts that serve application forms and little else, where any form of three fields is worth
   * filling (Workday asks its questions over several steps with no name or email in sight). Every
   * other page also holds searches, sign-ins and settings, so there the form must look like an
   * application first.
   */
  const FORM_HOSTS = [
    'boards.greenhouse.io', 'job-boards.greenhouse.io', 'boards.eu.greenhouse.io', 'job-boards.eu.greenhouse.io',
    'jobs.lever.co', 'jobs.eu.lever.co', 'jobs.ashbyhq.com', 'jobs.smartrecruiters.com', 'apply.workable.com',
    'smartapply.indeed.com', 'apply.indeed.com'
  ];
  const FORM_DOMAINS = ['myworkdayjobs.com', 'myworkdaysite.com', 'bamboohr.com', 'recruitee.com'];
  function isFormHost(hostname) {
    const h = String(hostname || '').toLowerCase();
    return FORM_HOSTS.includes(h) || FORM_DOMAINS.some((d) => h.endsWith('.' + d));
  }

  /** Which part of an applicant's details a field asks for, or null. */
  function identityKind(label, kind) {
    const t = humanize(label).toLowerCase() || String(label || '').toLowerCase();
    if (kind === 'file') return 'file';
    if (kind !== 'text') return null;
    if (/\b(first|given|last|family|full|legal|your) ?name\b|\bsurname\b|^name\b/.test(t)) return 'name';
    if (/\be-? ?mail\b/.test(t)) return 'email';
    if (/\b(phone|mobile|telephone)\b/.test(t)) return 'phone';
    if (/\blinked ?in\b/.test(t)) return 'linkedin';
    return null;
  }

  /** Whether fields (`{label, kind}`) look like a job application: two different personal details. */
  function looksLikeApplication(fields) {
    return new Set((fields || []).map((f) => identityKind(f.label, f.kind)).filter(Boolean)).size >= 2;
  }

  /** LinkedIn moves between pages without loading them, so the script is there on all of them but works only on Jobs. */
  function isCapturePage(site, pathname) {
    return site !== 'linkedin' || /^\/jobs(\/|$)/.test(String(pathname || ''));
  }

  /** The person's own list, with fields that did not take their value handed back to them. */
  function markFailed(checklist, failedLabels) {
    const left = [...failedLabels];
    return checklist.map((i) => {
      const at = i.state === 'filled' || i.state === 'check_this' ? left.indexOf(i.label) : -1;
      if (at < 0) return i;
      left.splice(at, 1);
      return { ...i, state: 'needs_you', detail: 'The page did not accept it. Please fill this one in.' };
    });
  }

  /** Whether a set of buttons is a Yes / No question. */
  function isYesNo(texts) {
    const t = Array.from(texts || [], (x) => cleanLabel(x).toLowerCase());
    return t.length >= 2 && t.includes('yes') && t.includes('no') && t.every((x) => ['yes', 'no', 'n/a', 'not applicable'].includes(x));
  }

  /** Whether a question carries the mark forms put on required ones. */
  function marksRequired(text) {
    return /(^\s*[*✱]|[*✱]\s*$|\(required\)\s*$)/iu.test(String(text || ''));
  }

  /** The option a plan value means, ignoring case and extra spaces; null when none fits. */
  function matchOption(options, value) {
    const norm = (s) => String(s || '').replace(/\s+/g, ' ').trim().toLowerCase();
    const want = norm(value);
    if (!want) return null;
    const list = Array.from(options || []);
    const hit = list.find((o) => norm(o) === want);
    return hit === undefined ? null : hit;
  }

  /** The most listings the app takes at once. */
  const MAX_SEND = 100;

  /**
   * What the "send jobs" panel offers: `main` and `second` are `{act, label}` with act 'send' or 'review'.
   * `unsent` and `sent` count the listings on the page; `said` is the outcome of the last press, if any.
   * Once every job on the page is in CeeVee there is nothing left to send, so the button leads on.
   */
  function capturePanel(unsent, sent, said) {
    const n = Math.min(unsent, MAX_SEND);
    const jobs = (k) => `${k} job${k === 1 ? '' : 's'}`;
    if (unsent === 0) {
      const one = sent === 1;
      return {
        main: { act: 'review', label: `Review ${one ? 'it' : 'them'} in CeeVee` },
        second: null,
        note: said || `${one ? 'This job is' : `These ${sent} jobs are`} in CeeVee. ${nextStep(sent)}`
      };
    }
    if (sent === 0) {
      return { main: { act: 'send', label: `Send ${jobs(n)} to CeeVee` }, second: null, note: said || 'Only the jobs shown on this page, only when you click.' };
    }
    return {
      main: { act: 'send', label: `Send ${n} more job${n === 1 ? '' : 's'}` },
      second: { act: 'review', label: 'Review in CeeVee' },
      note: said || `${jobs(sent)} on this page ${sent === 1 ? 'is' : 'are'} already in CeeVee.`
    };
  }

  const nextStep = (n) => (n === 1 ? 'Next: open it and apply.' : 'Next: choose which to apply to.');

  /** What to say after sending, from the app's reply. */
  function sentText(reply) {
    const { new: added = 0, duplicates = 0, blocked = 0 } = reply || {};
    const left = blocked > 0 ? ` ${blocked} left out, because you blocked the company.` : '';
    if (added + duplicates === 0) return left.trim() || 'CeeVee could not read these jobs.';
    const had = duplicates > 0 ? `${duplicates} ${added > 0 ? '' : duplicates === 1 ? 'job ' : 'jobs '}already in CeeVee` : '';
    const got = added > 0 ? `${added} job${added === 1 ? '' : 's'} added` : '';
    return `${[got, had].filter(Boolean).join(', ')}.${left} ${nextStep(added + duplicates)}`;
  }

  /** Where to download the CeeVee app. `from` says which part of the extension was used, and nothing about the person. */
  function getAppUrl(from) {
    return `https://ceevee.jobs/?utm_source=browser-extension&utm_medium=${from}#download`;
  }

  const lib = { MAX_SEND, capturePanel, sentText, getAppUrl, isYesNo, marksRequired, isFormHost, identityKind, looksLikeApplication, isCapturePage, markFailed, matchOption, cleanLabel, pickLabel, humanize, displayLabel, controlKind, summarize, summaryText, candidatePorts, cleanText, buildListing, siteOf, companyFromHost };
  if (typeof module !== 'undefined' && module.exports) module.exports = lib;
  else root.CeeVeeLib = lib;
})(typeof globalThis !== 'undefined' ? globalThis : this);
