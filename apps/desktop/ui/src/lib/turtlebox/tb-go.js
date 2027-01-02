/**
 * Turtlebox "go to": every action an empty state or hint names is a working link (docs/DESIGN-2.md,
 * "Empty states and hints"). Text such as "Import a statement, connect a bank, or add one by hand"
 * makes each of the three phrases a link to the place it names.
 *
 * The app decides what a target means (a screen name, "Settings > Family", "Add account"):
 *   setGoHandler((to) => router.open(to));
 * Without a handler, goTo dispatches a `tb:navigate` CustomEvent on window with the target as detail.
 */
export const GO_EVENT = 'tb:navigate';

let handler = null;

/** Set (or clear, with null) the function that takes the person to a target. */
export function setGoHandler(fn) {
  handler = typeof fn === 'function' ? fn : null;
}

/** Take the person to `to`. */
export function goTo(to) {
  if (handler) return handler(to);
  if (typeof window !== 'undefined') window.dispatchEvent(new CustomEvent(GO_EVENT, { detail: to }));
}

/**
 * For a sweep test: phrases in `text` that name an action but aren't inside a link. `phrases` are
 * regular expressions for the app's actions (/import a statement/i). `linked` removes the parts
 * that are links first (for Svelte, the <TbGoLink>…</TbGoLink> and <button>…</button> spans).
 */
export function unlinkedActions(text, phrases, linked = /<(TbGoLink|button|a)\b[\s\S]*?<\/\1>/g) {
  const plain = String(text).replace(linked, ' LINK ');
  const found = [];
  for (const p of phrases) {
    const m = plain.match(p);
    if (m) found.push(m[0]);
  }
  return found;
}
