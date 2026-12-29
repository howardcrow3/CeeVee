// Runs on Indeed and LinkedIn job search pages, and on careers pages of job systems with no public
// feed (iCIMS, Jobvite, Taleo, SuccessFactors, UKG, JazzHR, Paylocity, ADP, Oracle), that the person
// opened themselves. It reads the
// listings already shown on the page and, only when the person clicks, sends them to the CeeVee
// app on this computer. It never loads other pages, scrolls, signs in or clicks for them: reading
// the page in front of you is your own browsing, which these sites allow; crawling them is not.
/* global chrome, browser, CeeVeeLib */
(function () {
  const api = typeof browser !== 'undefined' ? browser : chrome;
  const L = CeeVeeLib;
  const site = L.siteOf(location.hostname);
  if (!site) return;

  const ask = (msg) =>
    new Promise((resolve) =>
      api.runtime.sendMessage(msg, (r) => resolve(r || { error: 'No answer from CeeVee.' }))
    );

  const text = (el, sel) => {
    const n = el.querySelector(sel);
    return n ? n.textContent : '';
  };

  /** The listings currently on the page, as CeeVee wants them. */
  function readListings() {
    const out = [];
    if (!L.isCapturePage(site, location.pathname)) return out;
    const seen = new Set();
    const add = (l) => {
      if (l && !seen.has(l.url)) {
        seen.add(l.url);
        out.push(l);
      }
    };
    if (site === 'linkedin') {
      for (const card of document.querySelectorAll('[data-occludable-job-id], [data-job-id]')) {
        add(
          L.buildListing('linkedin', {
            id: card.getAttribute('data-occludable-job-id') || card.getAttribute('data-job-id'),
            title: text(card, 'a.job-card-list__title, a.job-card-container__link, .job-card-list__title--link'),
            company: text(card, '.artdeco-entity-lockup__subtitle, .job-card-container__primary-description'),
            location: text(card, '.artdeco-entity-lockup__caption, .job-card-container__metadata-item')
          })
        );
      }
    } else if (site === 'careers') {
      // Careers pages on systems with no public feed: every link that points at one job.
      const company =
        (document.querySelector('meta[property="og:site_name"]') || {}).content ||
        L.companyFromHost(location.hostname) ||
        (document.title || '').split(/ [-|\u2013] /).pop();
      // UKG's results use a custom <ukg-link> element instead of <a>.
      for (const a of document.querySelectorAll('a[href], ukg-link[href]')) {
        const row = (a.parentElement || a).closest('.job-tile, tr, li, article, .job, [class*="job"]');
        const place = row ? text(row, '[class*="location"], .location, [data-field="location"]') : '';
        // Oracle's link is an empty overlay on a card: the title is in a sibling element.
        const title = a.textContent.trim() || (row ? text(row, '[class*="title"], h2, h3') : '');
        add(L.buildListing('careers', { url: a.href || new URL(a.getAttribute('href'), location.href).href, title, company, location: place }));
      }
    } else {
      for (const a of document.querySelectorAll('h2.jobTitle a[data-jk], a.jcs-JobTitle[data-jk]')) {
        const card = a.closest('.job_seen_beacon, li, .cardOutline') || a.parentElement;
        if (!card) continue;
        add(
          L.buildListing('indeed', {
            id: a.getAttribute('data-jk'),
            title: a.textContent,
            company: text(card, '[data-testid="company-name"], .companyName'),
            location: text(card, '[data-testid="text-location"], .companyLocation')
          })
        );
      }
    }
    return out;
  }

  // --- A small panel in a shadow root, so the page's styles cannot touch it. ---
  const host = document.createElement('div');
  host.dataset.ceevee = 'send';
  host.style.cssText = 'position:fixed;right:16px;bottom:16px;z-index:2147483647;font:13px system-ui,sans-serif;display:none';
  const root = host.attachShadow({ mode: 'closed' });
  root.innerHTML = `
    <style>
      .box{background:#fff;color:#111;border:1px solid #d1d5db;border-radius:10px;padding:10px 12px;box-shadow:0 8px 24px rgba(0,0,0,.18);display:flex;flex-direction:column;gap:6px;max-width:260px}
      .btn{background:#1f2937;color:#fff;border:1px solid #1f2937;border-radius:8px;padding:8px 12px;font:inherit;cursor:pointer}
      .btn.second{background:#fff;color:#1f2937;border-color:#d1d5db}
      .btn:disabled{opacity:.6;cursor:default}
      [hidden]{display:none}
      .note{color:#4b5563;margin:0}
    </style>
    <div class="box"><p class="note" id="note" role="status"></p><button class="btn" id="main"></button><button class="btn second" id="second" hidden></button></div>`;
  const note = root.getElementById('note');
  const main = root.getElementById('main');
  const second = root.getElementById('second');
  document.documentElement.appendChild(host);

  /** Links of the jobs already sent. */
  const sent = new Set();
  let said = ''; // the outcome of the last press, until the jobs on the page change
  let busy = false;
  let shown = '';

  const split = () => {
    const all = readListings();
    return { unsent: all.filter((j) => !sent.has(j.url)), known: all.filter((j) => sent.has(j.url)) };
  };

  function refresh() {
    if (busy) return;
    const { unsent, known } = split();
    const now = `${unsent.length}/${known.length}`;
    if (shown && now !== shown) said = '';
    shown = now;
    host.style.display = unsent.length + known.length > 0 ? 'block' : 'none';
    const p = L.capturePanel(unsent.length, known.length, said);
    note.textContent = p.note;
    main.textContent = p.main.label;
    main.dataset.act = p.main.act;
    second.hidden = !p.second;
    if (p.second) {
      second.textContent = p.second.label;
      second.dataset.act = p.second.act;
    }
  }

  async function press(button) {
    const review = button.dataset.act === 'review';
    const { unsent, known } = split();
    const jobs = (review ? known : unsent).slice(0, L.MAX_SEND);
    if (busy || jobs.length === 0) return;
    busy = true;
    main.disabled = second.disabled = true;
    button.textContent = review ? 'Opening…' : 'Sending…';
    // The button changes its meaning once the jobs are sent, so a double click must not press it twice.
    const [r] = await Promise.all([ask({ type: 'capture', jobs, show: review }), new Promise((done) => setTimeout(done, 600))]);
    busy = false;
    main.disabled = second.disabled = false;
    if (r.error) {
      said = r.status === 401 ? 'Connect CeeVee first: open the CeeVee icon in your toolbar.' : r.error;
    } else if (review) {
      said = r.ok.shown ? 'Open in CeeVee now. Switch to it if it did not come forward.' : 'Open CeeVee and go to Jobs to see them.';
    } else {
      said = L.sentText(r.ok);
      if (r.ok.new + r.ok.duplicates > 0) for (const j of jobs) sent.add(j.url);
    }
    shown = ''; // keep what was just said
    refresh();
  }
  for (const b of [main, second]) b.addEventListener('click', () => press(b));

  // The page loads more cards as the person scrolls; keep the count right without reading faster.
  let timer = null;
  new MutationObserver(() => {
    clearTimeout(timer);
    timer = setTimeout(refresh, 800);
  }).observe(document.body, { childList: true, subtree: true });
  ask({ type: 'sent' }).then((r) => {
    for (const url of r.ok || []) sent.add(url);
    refresh();
  });
})();
