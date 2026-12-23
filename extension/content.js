// Runs on job application pages. It reads the form, asks the CeeVee app what to fill, fills it,
// and shows the blank-field check. It never clicks Submit: that is always the person's.
/* global chrome, browser, CeeVeeLib */
(function () {
  const api = typeof browser !== 'undefined' ? browser : chrome;
  const L = CeeVeeLib;
  const ask = (msg) =>
    new Promise((resolve) =>
      api.runtime.sendMessage(msg, (r) => resolve(r || { error: 'No answer from CeeVee.' }))
    );

  function visible(el) {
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

  function labelFor(el) {
    const byFor = el.id ? document.querySelector(`label[for="${CSS.escape(el.id)}"]`) : null;
    const wrap = el.closest('label');
    const labelledBy = (el.getAttribute('aria-labelledby') || '')
      .split(/\s+/)
      .map((id) => (document.getElementById(id) || {}).textContent || '')
      .join(' ');
    const group = el.closest('fieldset');
    return L.pickLabel({
      labelText: (byFor && byFor.textContent) || (wrap && wrap.textContent) || '',
      ariaLabelledBy: labelledBy,
      ariaLabel: el.getAttribute('aria-label'),
      legend: group && group.querySelector('legend') ? group.querySelector('legend').textContent : '',
      nearby: nearbyText(el),
      placeholder: el.getAttribute('placeholder'),
      title: el.getAttribute('title'),
      name: el.getAttribute('name'),
      id: el.id
    });
  }

  let counter = 0;
  const byId = new Map();
  const pause = (ms) => new Promise((r) => setTimeout(r, ms));

  /** Where the form is: the page, or on a candidate portal the open pop-up. */
  function scope() {
    if (!L.needsDialog(location.hostname)) return document;
    const dialogs = Array.from(document.querySelectorAll('[role="dialog"], [aria-modal="true"], dialog[open]'));
    return dialogs.find((d) => visible(d) && d.querySelectorAll('input, textarea, select').length >= 3) || null;
  }

  /** Script-built dropdowns (react-select and the like): a text input that opens a list. */
  function isCombobox(el) {
    return el.tagName === 'INPUT' && (el.getAttribute('role') === 'combobox' || el.hasAttribute('aria-haspopup'));
  }

  function listOptions(el) {
    const id = el.getAttribute('aria-controls') || el.getAttribute('aria-owns');
    const list = (id && document.getElementById(id)) || document.querySelector('[role="listbox"]');
    return list ? Array.from(list.querySelectorAll('[role="option"]')) : [];
  }

  function press(el, key) {
    for (const type of ['keydown', 'keyup']) {
      el.dispatchEvent(new KeyboardEvent(type, { key, code: key, bubbles: true, cancelable: true }));
    }
  }

  /** Open a script-built dropdown so its choices exist in the page. */
  async function openCombobox(el) {
    el.focus();
    el.dispatchEvent(new MouseEvent('mousedown', { bubbles: true, cancelable: true }));
    press(el, 'ArrowDown');
    for (let i = 0; i < 10 && !listOptions(el).length; i += 1) await pause(50);
    return listOptions(el);
  }

  function closeCombobox(el) {
    press(el, 'Escape');
    el.blur();
  }

  async function readFields() {
    byId.clear();
    const out = [];
    const area = scope() || document;
    for (const el of area.querySelectorAll('input, textarea, select')) {
      const kind = L.controlKind(el.tagName, el.getAttribute('type'));
      if (!kind || !visible(el)) continue;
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
        kind: combo ? 'select' : kind,
        options,
        required: el.required || el.getAttribute('aria-required') === 'true'
      });
    }
    return out;
  }

  /** Set a value the way a person typing would, so the page's own scripts notice. */
  async function setValue(el, value) {
    if (isCombobox(el)) {
      const options = await openCombobox(el);
      const hit = L.matchOption(options.map((o) => o.textContent.trim()), value);
      const opt = hit === null ? null : options.find((o) => o.textContent.trim() === hit);
      if (opt) opt.dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true }));
      else closeCombobox(el);
      return;
    }
    if (el.tagName === 'SELECT') {
      const hit = L.matchOption(Array.from(el.options).map((o) => o.text), value);
      const opt = hit === null ? null : Array.from(el.options).find((o) => o.text === hit);
      if (!opt) return;
      el.value = opt.value;
    } else {
      const proto = el.tagName === 'TEXTAREA' ? HTMLTextAreaElement : HTMLInputElement;
      Object.getOwnPropertyDescriptor(proto.prototype, 'value').set.call(el, value);
    }
    el.dispatchEvent(new Event('input', { bubbles: true }));
    el.dispatchEvent(new Event('change', { bubbles: true }));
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
    const reply = await ask({
      type: 'plan',
      request: {
        url: location.href,
        page_text: ((scope() || document.body).innerText || '').slice(0, 20000),
        fields: await readFields()
      }
    });
    if (reply.error) return { error: reply.error };
    const plan = reply.ok;
    if (plan.refused) return { refused: plan.refused };
    for (const step of plan.steps) {
      const el = byId.get(step.field_id);
      if (!el) continue;
      if (step.action === 'fill') await setValue(el, step.value);
      else await attach(el, step.value);
    }
    return { plan };
  }

  // --- A small panel in a shadow root, so the page's styles cannot touch it. ---
  const host = document.createElement('div');
  host.style.cssText = 'position:fixed;right:16px;bottom:16px;z-index:2147483647;font:13px system-ui,sans-serif';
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

  // Offer the button only on pages that look like a form worth filling.
  function offer() {
    const area = scope();
    const worth = area && area.querySelectorAll('input, textarea, select').length >= 3;
    if (worth && !host.isConnected) document.documentElement.append(host);
    // A pop-up form goes away when it is closed, and the button goes with it.
    else if (!worth && host.isConnected && L.needsDialog(location.hostname)) {
      panel.hidden = true;
      host.remove();
    }
  }
  offer();
  new MutationObserver(offer).observe(document.documentElement, { childList: true, subtree: true });
})();
