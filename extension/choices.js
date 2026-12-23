/*
 * Questions answered by picking one of a set: radio buttons, script-built ones, and Yes / No button
 * pairs. Adds `CeeVeeLib.choices`. Loaded after lib.js by the extension, and by the app's own
 * browser (crates/ceevee-apply/src/chrome.rs), so both read and answer these the same way.
 */
(function (root) {
  const L = root.CeeVeeLib;
  const pause = (ms) => new Promise((r) => setTimeout(r, ms));

  function visible(el) {
    if (el.getAttribute('aria-hidden') === 'true') return false; // a script's own helper field
    const r = el.getBoundingClientRect();
    const s = getComputedStyle(el);
    return (r.width > 0 || el.type === 'file') && s.visibility !== 'hidden' && s.display !== 'none';
  }

  const CHOICES = 'input[type="radio"], [role="radio"], [role="group"] button';

  const isYesNoGroup = (group) => !!group && L.isYesNo(Array.from(group.querySelectorAll('button'), (b) => b.textContent));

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
    const group = el.closest('[role="group"]');
    return isYesNoGroup(group) ? Array.from(group.querySelectorAll('button')) : [];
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

  /** Pick the choice that reads `value`. False when there is none or the page did not show it as picked. */
  async function choose(set, value) {
    const texts = set.map(choiceText);
    const el = set[texts.indexOf(L.matchOption(texts, value))];
    if (!el) return false;
    if (chosen(el)) return true; // pressing a chosen button again can clear it
    // A button with no type also submits its form when pressed. Answering a question must never do that.
    const hold = (e) => {
      e.preventDefault();
      e.stopImmediatePropagation();
    };
    window.addEventListener('submit', hold, true);
    el.click();
    window.removeEventListener('submit', hold, true);
    for (let i = 0; i < 6 && !chosen(el); i += 1) await pause(50);
    return chosen(el);
  }

  L.choices = { CHOICES, visible, choiceSet, choiceText, choiceVisible, isYesNoGroup, questionFor, choose };
})(typeof globalThis !== 'undefined' ? globalThis : this);
