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
  host.style.cssText = 'position:fixed;right:16px;bottom:16px;z-index:2147483647;font:13px system-ui,sans-serif;display:none';
  const root = host.attachShadow({ mode: 'closed' });
  root.innerHTML = `
    <style>
      .box{background:#fff;color:#111;border:1px solid #d1d5db;border-radius:10px;padding:10px 12px;box-shadow:0 8px 24px rgba(0,0,0,.18);display:flex;flex-direction:column;gap:6px;max-width:260px}
      .btn{background:#1f2937;color:#fff;border:0;border-radius:8px;padding:8px 12px;font:inherit;cursor:pointer}
      .btn:disabled{opacity:.6;cursor:default}
      .note{color:#6b7280;margin:0}
    </style>
    <div class="box"><button class="btn" id="send"></button><p class="note" id="note">Only the jobs shown on this page, only when you click.</p></div>`;
  const send = root.getElementById('send');
  const note = root.getElementById('note');
  document.documentElement.appendChild(host);

  let count = 0;
  let sentBusy = false;
  function refresh() {
    count = readListings().length;
    host.style.display = count > 0 ? 'block' : 'none';
    if (!sentBusy) send.textContent = `Send ${count} job${count === 1 ? '' : 's'} to CeeVee`;
  }

  send.addEventListener('click', async () => {
    sentBusy = true;
    send.disabled = true;
    send.textContent = 'Sending…';
    const r = await ask({ type: 'capture', jobs: readListings() });
    sentBusy = false;
    send.disabled = false;
    if (r.error) {
      note.textContent = r.status === 401 ? 'Connect CeeVee first: open the CeeVee icon in your toolbar.' : r.error;
    } else {
      const n = r.ok.new;
      note.textContent = n === 0 ? 'CeeVee already has these jobs.' : `Sent. ${n} new in CeeVee.`;
    }
    refresh();
  });

  // The page loads more cards as the person scrolls; keep the count right without reading faster.
  let timer = null;
  new MutationObserver(() => {
    clearTimeout(timer);
    timer = setTimeout(refresh, 800);
  }).observe(document.body, { childList: true, subtree: true });
  refresh();
})();
