// Runs on job application pages. It reads the form, asks the CeeVee app what to fill, fills it,
// and shows the blank-field check. It never clicks Submit: that is always the person's.
/* global chrome, browser, CeeVeeLib */
(function () {
  // Pressing "Fill this page" in the toolbar adds this script to any page; it may be there already.
  if (globalThis.CeeVeeFill) return;
  const api = typeof browser !== 'undefined' ? browser : chrome;
  const L = CeeVeeLib;
  const ask = (msg) =>
    new Promise((resolve) =>
      api.runtime.sendMessage(msg, (r) => resolve(r || { error: 'No answer from CeeVee.' }))
    );

  const pause = (ms) => new Promise((r) => setTimeout(r, ms));

  function visible(el) {
    if (el.getAttribute('aria-hidden') === 'true') return false; // a script's own helper field
    const r = el.getBoundingClientRect();
    const s = getComputedStyle(el);
    return (r.width > 0 || el.type === 'file') && s.visibility !== 'hidden' && s.display !== 'none';
  }

  /**
   * Question text near a field on pages that do not use <label>: the closest label-like element
   * before it, inside the smallest wrapper that holds only this one field.
   */
  function nearbyText(el) {
    let node = el.parentElement;
    for (let depth = 0; node && depth < 4; depth += 1, node = node.parentElement) {
      if (node.querySelectorAll('input:not([type=hidden]), textarea, select').length > 1) return '';
      let found = '';
      for (const c of node.querySelectorAll('label, legend, [class*="label" i], [data-label], h3, h4')) {
        if (c.contains(el) || c.querySelector('input, textarea, select')) continue;
        if (!(c.compareDocumentPosition(el) & Node.DOCUMENT_POSITION_FOLLOWING)) continue;
        const t = (c.textContent || '').replace(/\s+/g, ' ').trim();
        if (t && t.length <= 200) found = t;
      }
      if (found) return found;
    }
    return '';
  }

  const CONTROLS = 'input, textarea, select';

  /** Every form control in an area, including inside web components (SmartRecruiters builds its form from them). */
  function controls(area, selector = CONTROLS) {
    const out = [];
    for (const el of area.querySelectorAll('*')) {
      if (el.matches(selector)) out.push(el);
      if (el.shadowRoot) out.push(...controls(el.shadowRoot, selector));
    }
    return out;
  }

  // --- Questions answered by picking one of a set: radio buttons, script-built ones, and Yes / No button pairs. ---
  const CHOICES = 'input[type="radio"], [role="radio"], [role="group"] button';

  /** Every choice of the question `el` belongs to, or [] when it is not one (a toolbar, a lone button). */
  function choiceSet(el) {
    const tree = el.getRootNode();
    if (el.matches('input')) {
      if (!el.name) return [el];
      return Array.from(tree.querySelectorAll('input[type="radio"]')).filter((x) => x.name === el.name && x.form === el.form);
    }
    if (el.getAttribute('role') === 'radio') {
      const group = el.closest('[role="radiogroup"]') || el.parentElement;
      return Array.from(group.querySelectorAll('[role="radio"]'));
    }
    const buttons = Array.from(el.closest('[role="group"]').querySelectorAll('button'));
    return L.isYesNo(buttons.map((b) => b.textContent)) ? buttons : [];
  }

  function choiceText(el) {
    const named = (el.getAttribute('aria-labelledby') || '')
      .split(/\s+/)
      .map((id) => (el.getRootNode().getElementById(id) || {}).textContent || '')
      .join(' ');
    const label = el.labels && el.labels[0] ? el.labels[0].textContent : '';
    return L.cleanLabel(label || named || el.getAttribute('aria-label') || el.textContent || el.value);
  }

  /** Often the round button itself is hidden and only its label is drawn. */
  const choiceVisible = (el) => visible(el) || Array.from(el.labels || []).some(visible);

  const chosen = (el) => el.checked === true || el.getAttribute('aria-checked') === 'true' || el.getAttribute('aria-pressed') === 'true';

  /** The question a set of choices answers, as written on the page (the words above it that are not a choice), and whether it is marked required. */
  function questionFor(set) {
    // Some forms draw the mark with a style, so it is in the class name and not in the words.
    const found = (text, el) => ({ text, required: L.marksRequired(text) || /(^|[\s_-])required/i.test((el && el.getAttribute('class')) || '') });
    const own = new Set(set.flatMap((el) => Array.from(el.labels || [])));
    const isChoice = (n) => set.includes(n) || own.has(n) || set.some((el) => n.contains(el)) || [...own].some((l) => l.contains(n));
    const tree = set[0].getRootNode();
    let node = set[0].parentElement;
    for (let depth = 0; node && depth < 9; depth += 1, node = node.parentElement) {
      if (!set.every((el) => node.contains(el))) continue;
      const others = Array.from(node.querySelectorAll('input:not([type="hidden"]), textarea, select, [role="radio"]'));
      // Another question is in here too, so any words found would be a guess. (Ashby keeps a hidden checkbox beside its buttons.)
      if (others.some((el) => !set.includes(el) && !(el.type === 'checkbox' && set[0].tagName === 'BUTTON'))) return found('');
      const ids = (node.getAttribute('aria-labelledby') || '').split(/\s+/).filter(Boolean);
      const named = ids.map((id) => (tree.getElementById(id) || {}).textContent || '').join(' ') || node.getAttribute('aria-label') || '';
      if (named.trim()) return found(named, tree.getElementById(ids[0]));
      for (const n of node.querySelectorAll('legend, label, h2, h3, h4, h5, p, [class*="label" i], [class*="question" i], [class*="title" i]')) {
        if (isChoice(n) || !(n.compareDocumentPosition(set[0]) & Node.DOCUMENT_POSITION_FOLLOWING)) continue;
        const t = (n.textContent || '').trim();
        if (t && t.length <= 1000) return found(t, n);
      }
      // Plain text with nothing to mark it as a label.
      for (const n of node.childNodes) {
        if (n.nodeType === Node.ELEMENT_NODE && set.some((el) => n.contains(el))) break;
        const t = (n.textContent || '').trim();
        if (t && n.nodeType !== Node.COMMENT_NODE && t.length <= 1000) return found(t);
      }
    }
    return found((tree.host && tree.host.getAttribute('label')) || '');
  }

  async function choose(set, value) {
    const texts = set.map(choiceText);
    const el = set[texts.indexOf(L.matchOption(texts, value))];
    if (!el) return false;
    if (chosen(el)) return true; // pressing a chosen button again can clear it
    el.click();
    for (let i = 0; i < 6 && !chosen(el); i += 1) await pause(50);
    return chosen(el);
  }

  function labelFor(el) {
    const tree = el.getRootNode(); // the page, or the web component the field is in
    const byFor = el.id ? tree.querySelector(`label[for="${CSS.escape(el.id)}"]`) : null;
    const wrap = el.closest('label');
    const labelledBy = (el.getAttribute('aria-labelledby') || '')
      .split(/\s+/)
      .map((id) => (tree.getElementById(id) || {}).textContent || '')
      .join(' ');
    const group = el.closest('fieldset');
    // An upload button often says only "Attach"; what to attach is on the group around it.
    if (el.type === 'file') {
      const g = el.closest('[role="group"]');
      const named = g && (tree.getElementById(g.getAttribute('aria-labelledby')) || {}).textContent;
      const text = L.cleanLabel(named || (g && g.getAttribute('aria-label')));
      if (text) return text;
    }
    return L.pickLabel({
      labelText: (byFor && byFor.textContent) || (wrap && wrap.textContent) || '',
      ariaLabelledBy: labelledBy,
      ariaLabel: el.getAttribute('aria-label') || (tree.host && tree.host.getAttribute('label')),
      legend: group && group.querySelector('legend') ? group.querySelector('legend').textContent : '',
      nearby: nearbyText(el),
      placeholder: el.getAttribute('placeholder'),
      title: el.getAttribute('title'),
      name: el.getAttribute('name'),
      id: el.id
    });
  }

  let counter = 0;
  const byId = new Map(); // a control, or the array of choices that make up one question

  let forced = false; // the person asked for the button on this page

  function describe(area) {
    const out = [];
    for (const el of controls(area)) {
      const kind = L.controlKind(el.tagName, el.getAttribute('type'));
      if (kind && visible(el)) out.push({ label: labelFor(el), kind });
    }
    return out;
  }

  /**
   * The part of the page that holds the application, or null. A pop-up with an application in it
   * wins over the page behind it (my.greenhouse.io opens applications that way).
   */
  function scope() {
    const dialogs = document.querySelectorAll('[role="dialog"], [aria-modal="true"], dialog[open]');
    for (const d of dialogs) {
      if (visible(d) && L.looksLikeApplication(describe(d))) return d;
    }
    if (forced) return document.body;
    // Signing in and creating accounts stay with the person.
    if (Array.from(document.querySelectorAll('input[type="password"]')).some(visible)) return null;
    if (L.isFormHost(location.hostname)) return controls(document).length >= 3 ? document.body : null;
    return L.looksLikeApplication(describe(document)) ? document.body : null;
  }

  /** Script-built dropdowns (react-select and the like): a text input that opens a list. */
  function isCombobox(el) {
    return el.tagName === 'INPUT' && (el.getAttribute('role') === 'combobox' || el.hasAttribute('aria-haspopup'));
  }

  function listOptions(el) {
    const id = el.getAttribute('aria-controls') || el.getAttribute('aria-owns');
    const list = id && el.getRootNode().getElementById(id);
    return list ? Array.from(list.querySelectorAll('[role="option"]')) : [];
  }

  /** Open a script-built dropdown so its choices exist in the page. */
  async function openCombobox(el) {
    el.focus();
    await pause(20);
    // The whole press, because sites differ in which part of it opens the list (Greenhouse: mouseup).
    for (const type of ['pointerdown', 'mousedown', 'pointerup', 'mouseup', 'click']) {
      const Kind = type.startsWith('pointer') ? PointerEvent : MouseEvent;
      el.dispatchEvent(new Kind(type, { bubbles: true, cancelable: true, button: 0 }));
    }
    for (let i = 0; i < 6 && !listOptions(el).length; i += 1) await pause(50);
    if (!listOptions(el).length) {
      el.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowDown', code: 'ArrowDown', keyCode: 40, bubbles: true, cancelable: true }));
      await pause(100);
    }
    return listOptions(el);
  }

  // Never by pressing Escape: a pop-up form listens for that too, and would close with everything in it.
  const closeCombobox = (el) => el.blur();

  async function readFields() {
    byId.clear();
    const out = [];
    const area = scope() || document.body;
    const seen = new Set();
    for (const el of controls(area, `${CONTROLS}, ${CHOICES}`)) {
      if (el.matches(CHOICES)) {
        if (seen.has(el)) continue;
        const set = choiceSet(el).filter((x) => !x.disabled && choiceVisible(x));
        set.forEach((x) => seen.add(x));
        if (set.length < 2) continue;
        const id = `c${(counter += 1)}`;
        byId.set(id, set);
        const question = questionFor(set);
        out.push({
          id,
          label: L.cleanLabel(question.text),
          // To the app this is a list to pick one answer from, the same as a dropdown.
          kind: 'select',
          options: set.map(choiceText),
          required: question.required || set.some((x) => x.required) || !!set[0].closest('[aria-required="true"]')
        });
        continue;
      }
      const kind = L.controlKind(el.tagName, el.getAttribute('type'));
      if (!kind || !visible(el)) continue;
      // The hidden half of a Yes / No button pair.
      if (kind === 'checkbox' && el.closest('[role="group"]') && L.isYesNo(Array.from(el.closest('[role="group"]').querySelectorAll('button'), (b) => b.textContent))) continue;
      const combo = kind === 'text' && isCombobox(el);
      let options = kind === 'select' ? Array.from(el.options).map((o) => o.text.trim()) : [];
      if (combo) {
        options = (await openCombobox(el)).map((o) => o.textContent.trim());
        closeCombobox(el);
      }
      const id = `c${(counter += 1)}`;
      byId.set(id, el);
      out.push({
        id,
        label: labelFor(el),
        kind: options.length ? 'select' : kind,
        options,
        required: el.required || el.getAttribute('aria-required') === 'true'
      });
    }
    return out;
  }

  /** Set a value the way a person typing would, so the page's own scripts notice. False when it did not take. */
  async function setValue(el, value) {
    if (Array.isArray(el)) return choose(el, value);
    if (isCombobox(el)) {
      const options = await openCombobox(el);
      const hit = L.matchOption(options.map((o) => o.textContent), value);
      if (hit !== null) {
        options.find((o) => o.textContent === hit).click();
        await pause(50);
        closeCombobox(el);
        return true;
      }
      closeCombobox(el);
      // A list that searches as you type needs the person to pick the right entry.
      if (options.length || el.getAttribute('aria-autocomplete') === 'list') return false;
    }
    if (el.tagName === 'SELECT') {
      const hit = L.matchOption(Array.from(el.options).map((o) => o.text), value);
      if (hit === null) return false;
      el.value = Array.from(el.options).find((o) => o.text === hit).value;
    } else {
      const proto = el.tagName === 'TEXTAREA' ? HTMLTextAreaElement : HTMLInputElement;
      Object.getOwnPropertyDescriptor(proto.prototype, 'value').set.call(el, value);
    }
    el.dispatchEvent(new Event('input', { bubbles: true }));
    el.dispatchEvent(new Event('change', { bubbles: true }));
    return true;
  }

  async function attach(el, kind) {
    const r = await ask({ type: 'document', kind });
    if (r.error || !r.ok) return false;
    const bytes = Uint8Array.from(atob(r.ok.data_base64), (c) => c.charCodeAt(0));
    const file = new File([bytes], r.ok.file_name, { type: 'application/pdf' });
    const dt = new DataTransfer();
    dt.items.add(file);
    el.files = dt.files;
    el.dispatchEvent(new Event('change', { bubbles: true }));
    return true;
  }

  async function fill() {
    const fields = await readFields();
    const reply = await ask({
      type: 'plan',
      request: {
        url: location.href,
        page_text: ((scope() || document.body).innerText || '').slice(0, 20000),
        fields
      }
    });
    if (reply.error) return { error: reply.error };
    const plan = reply.ok;
    if (plan.refused) return { refused: plan.refused };
    const failed = [];
    for (const step of plan.steps) {
      const el = byId.get(step.field_id);
      const ok = el && (step.action === 'fill' ? await setValue(el, step.value) : await attach(el, step.value));
      if (!ok) failed.push((fields.find((f) => f.id === step.field_id) || {}).label);
    }
    if (failed.length) {
      plan.checklist = L.markFailed(plan.checklist, failed);
      plan.ready_to_submit = false;
    }
    return { plan };
  }

  // --- A small panel in a shadow root, so the page's styles cannot touch it. ---
  const host = document.createElement('div');
  // Job system pages can also show the "Send jobs" box in the same corner: sit above it.
  const bottom = L.siteOf(location.hostname) === 'careers' ? 110 : 16;
  host.style.cssText = `position:fixed;inset:auto 16px ${bottom}px auto;margin:0;padding:0;border:0;background:transparent;overflow:visible;z-index:2147483647;font:13px system-ui,sans-serif`;
  host.setAttribute('data-ceevee', 'fill');
  host.popover = 'manual';
  const root = host.attachShadow({ mode: 'closed' });
  const css = `
    .btn{background:#1f2937;color:#fff;border:0;border-radius:8px;padding:10px 14px;font:inherit;cursor:pointer}
    .btn:disabled{opacity:.6;cursor:default}
    .panel{background:#fff;color:#111;border:1px solid #d1d5db;border-radius:10px;padding:12px;width:320px;max-height:60vh;overflow:auto;box-shadow:0 8px 24px rgba(0,0,0,.18);margin-bottom:8px}
    .panel h3{margin:0 0 6px;font-size:13px}
    ul{list-style:none;margin:8px 0 0;padding:0}
    li{padding:4px 0;border-top:1px solid #eee}
    .tag{display:inline-block;min-width:74px;font-weight:600}
    .needs_you{color:#b91c1c}.check_this{color:#92400e}.left_blank{color:#6b7280}.filled{color:#166534}
    .detail{color:#6b7280;display:block}
    .row{display:flex;gap:8px;margin-top:8px}
    .ghost{background:transparent;color:#111;border:1px solid #d1d5db}
  `;
  const style = document.createElement('style');
  style.textContent = css;
  const box = document.createElement('div');
  const panel = document.createElement('div');
  panel.className = 'panel';
  panel.hidden = true;
  const button = document.createElement('button');
  button.className = 'btn';
  button.textContent = 'Fill with CeeVee';
  box.append(panel, button);
  root.append(style, box);

  const TAG = { filled: 'Filled', check_this: 'Check this', needs_you: 'Needs you', left_blank: 'Left blank' };

  function show(title, bodyNodes) {
    panel.replaceChildren();
    const h = document.createElement('h3');
    h.textContent = title;
    panel.append(h, ...bodyNodes);
    const row = document.createElement('div');
    row.className = 'row';
    const close = document.createElement('button');
    close.className = 'btn ghost';
    close.textContent = 'Close';
    close.onclick = () => (panel.hidden = true);
    row.append(close);
    panel.append(row);
    panel.hidden = false;
  }

  function line(text) {
    const p = document.createElement('p');
    p.textContent = text;
    p.style.margin = '0';
    return p;
  }

  button.onclick = async () => {
    button.disabled = true;
    try {
      const r = await fill();
      if (r.error) {
        show('CeeVee could not fill this page', [line(r.error), line('Open the CeeVee app and connect this browser from the CeeVee icon in the toolbar.')]);
      } else if (r.refused) {
        show('CeeVee leaves this page to you', [line(r.refused)]);
      } else {
        const list = document.createElement('ul');
        for (const i of r.plan.checklist) {
          const li = document.createElement('li');
          const tag = document.createElement('span');
          tag.className = `tag ${i.state}`;
          tag.textContent = TAG[i.state] || i.state;
          const label = document.createElement('span');
          label.textContent = ` ${L.displayLabel(i.label, i.kind)}`;
          const detail = document.createElement('span');
          detail.className = 'detail';
          detail.textContent = i.detail;
          li.append(tag, label, detail);
          list.append(li);
        }
        show(L.summaryText(r.plan.checklist, r.plan.ready_to_submit), [list]);
      }
    } finally {
      button.disabled = false;
    }
  };

  /**
   * Show the button while there is an application on the page. For a pop-up it lives inside the
   * pop-up (as a popover, so it is not clipped or moved): a modal ignores clicks outside itself, or
   * closes on them.
   */
  function offer() {
    if (button.disabled) return; // filling
    const area = scope();
    const home = !area ? null : area === document.body ? document.documentElement : area;
    if (host.parentElement === home) return;
    panel.hidden = true;
    host.remove();
    if (!home) return;
    home.append(host);
    if (host.showPopover) host.showPopover();
  }
  let timer = null;
  const later = () => {
    if (timer === null) timer = setTimeout(() => ((timer = null), offer()), 250);
  };
  offer();
  // Attributes too: some pages show a form that was there all along.
  new MutationObserver(later).observe(document.documentElement, { childList: true, subtree: true, attributes: true, attributeFilter: ['class', 'style', 'hidden', 'open'] });

  // Changes inside web components are not reported to the page, so look now and then as well.
  setInterval(later, 2000);

  /** Called from the toolbar button. Says whether there is anything here to fill. */
  globalThis.CeeVeeFill = {
    show() {
      if (L.siteOf(location.hostname) === 'linkedin') return false; // CeeVee never fills LinkedIn's own forms
      if (!describe(document).length) return false;
      forced = true;
      offer();
      return true;
    }
  };
})();
