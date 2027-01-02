/*
 * Questions answered by picking one of a set: radio buttons, script-built ones, Yes / No button
 * pairs, and dropdowns built by script. Adds `CeeVeeLib.choices`. Loaded after lib.js by the extension, and by the app's own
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
      // One that opens only once "Other" is picked belongs to this question.
      const opensLater = (el) => (el.type === 'text' || el.tagName === 'TEXTAREA') && !visible(el);
      if (others.some((el) => !set.includes(el) && !opensLater(el) && !(el.type === 'checkbox' && set[0].tagName === 'BUTTON'))) return found('');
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

  /** Every tick box of the question `el` belongs to: those that share its name, or those in its own part of the form. */
  function boxSet(el) {
    const boxes = (root) => Array.from(root.querySelectorAll('input[type="checkbox"]')).filter((x) => x.form === el.form);
    const named = el.name ? boxes(el.getRootNode()).filter((x) => x.name === el.name) : [];
    if (named.length > 1) {
      // Lever's "Custom" has no name but sits in the same list.
      const list = el.closest('ul');
      return list && named.every((x) => list.contains(x)) ? boxes(list) : named;
    }
    const part = el.closest('fieldset, [role="group"]');
    return part ? boxes(part) : [el];
  }

  const SHORT = 40;

  /**
   * What a box on its own asks. Many forms put the statement above the box and only "Acknowledge" beside
   * it, and a person must never be asked to agree to words they cannot see. Null when its own label says it all.
   */
  function statementFor(el) {
    const own = choiceText(el);
    if (!el.closest('fieldset') && own.length > SHORT) return null;
    const q = questionFor([el]);
    const above = L.cleanLabel(q.text);
    if (!above) return null;
    return { text: own && !above.includes(own) ? `${above}: ${own}` : above, required: q.required };
  }

  /** Tick exactly the boxes that read one of `values`. False when one is missing or the page did not take it. */
  async function tick(set, values) {
    const texts = set.map(choiceText);
    if (!values.every((v) => texts.includes(v))) return false;
    for (const [i, el] of set.entries()) {
      const want = values.includes(texts[i]);
      if (el.checked !== want) el.click();
      for (let n = 0; n < 6 && el.checked !== want; n += 1) await pause(50);
    }
    return set.every((el, i) => el.checked === values.includes(texts[i]));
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

  /** The choices a script-built dropdown offers; none when it only lists them as you type. */
  async function comboboxOptions(el) {
    const texts = (await openCombobox(el)).map((o) => o.textContent.trim());
    closeCombobox(el);
    return texts;
  }

  /** Whether the closed dropdown shows this choice, in the box or right beside it. */
  function shows(el, text) {
    const want = L.cleanLabel(text);
    // A list of dialing codes offers "United States +1" and then shows only "+1".
    const code = (/\S\s*(\+\d+)$/.exec(want) || [])[1];
    if (L.cleanLabel(el.value) === want) return true;
    let node = el.parentElement;
    for (let depth = 0; node && depth < 4; depth += 1, node = node.parentElement) {
      // Another question is in here too, and its answer may read the same.
      if (Array.from(node.querySelectorAll('input:not([type="hidden"])')).some((x) => x !== el && visible(x))) return false;
      if (Array.from(node.querySelectorAll('*')).some((x) => x.tagName !== 'LABEL' && [want, code].includes(L.cleanLabel(x.textContent)))) return true;
    }
    return false;
  }

  /** A dropdown that lists matches as you type, such as a list of cities. */
  const searches = (el) => el.getAttribute('aria-autocomplete') === 'list';

  /** Type into a searching list, then pick the entry that reads exactly `value`. Any other entry could be another place. */
  async function searchFor(el, value) {
    const type = (text) => {
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(el, text);
      el.dispatchEvent(new Event('input', { bubbles: true }));
    };
    // "Boston, Massachusetts" of "Boston, Massachusetts, United States": the country narrows nothing.
    type(value.split(',').slice(0, 2).join(','));
    let hit;
    for (let i = 0; i < 40 && !hit; i += 1) {
      await pause(100);
      hit = listOptions(el).find((o) => L.matchOption([o.textContent], value) !== null);
    }
    if (hit) hit.click();
    else type('');
    await pause(50);
    closeCombobox(el);
    if (!hit) return false;
    for (let i = 0; i < 6 && !shows(el, value); i += 1) await pause(50);
    return shows(el, value);
  }

  /** Pick the choice that reads `value`. False when it did not take; null when the box takes plain text. */
  async function pickFromCombobox(el, value) {
    const options = await openCombobox(el);
    const hit = L.matchOption(options.map((o) => o.textContent), value);
    if (hit !== null) {
      options.find((o) => o.textContent === hit).click();
      await pause(50);
      closeCombobox(el);
      for (let i = 0; i < 6 && !shows(el, hit); i += 1) await pause(50);
      return shows(el, hit);
    }
    if (!options.length && searches(el)) return searchFor(el, value);
    closeCombobox(el);
    return options.length ? false : null;
  }

  L.choices = { CHOICES, visible, choiceSet, choiceText, choiceVisible, isYesNoGroup, questionFor, boxSet, statementFor, choose, tick, isCombobox, comboboxOptions, searches, pickFromCombobox };
})(typeof globalThis !== 'undefined' ? globalThis : this);
