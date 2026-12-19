/**
 * Turtlebox staged setup (docs/ONBOARDING.md). Framework-free rules shared by the Svelte pieces
 * (svelte/TbSectionList.svelte, TbStageBars, TbStepDots, TbLaterCard, TbRevealedSoFar) and by
 * plain-HTML apps.
 *
 * A setup has a few stages. Each stage lists sections. A section is found in the person's data
 * or answered: "I don't have any" (none), "Do it later" (later) or Done. Later keeps a way back.
 */

/** Section statuses, in the order the list explains them. */
export const SECTION_STATUSES = ['found', 'open', 'none', 'later', 'done'];

/** Default words for each status in the answer column. Apps may override any of them. */
export const ANSWER_TEXT = {
  found: 'Found in your data',
  open: 'Not answered',
  none: "I don't have any",
  later: 'Left for later',
  done: 'Done',
};

/** The answer column's words for `status`, with the app's overrides. */
export function answerText(status, overrides = {}) {
  return overrides[status] ?? ANSWER_TEXT[status] ?? '';
}

/** True once the person has said something about the section (or the data has). */
export function isAnswered(status) {
  return status !== 'open';
}

/** True when the section's mark is a check: done, or nothing to do. */
export function isChecked(status) {
  return status === 'done' || status === 'none';
}

/** How many sections have an answer. */
export function answeredCount(sections) {
  return sections.filter((s) => isAnswered(s.status)).length;
}

/** The first section still to do (open or found), for "Continue with …". */
export function nextOpen(sections) {
  return sections.find((s) => s.status === 'open' || s.status === 'found') ?? null;
}

/** How full the current stage's bar is on step `at` of `steps`: never quite full until it's done. */
export function stageFill(at, steps) {
  return steps > 0 ? Math.min(1, ((Math.max(0, at) + 1) / steps) * 0.9) : 0;
}

/**
 * The state of one stage bar. `current` is the stage under way (ignored once setup is done);
 * `done` means setup is finished or skipped, when each bar shows how much of its stage is answered.
 * Returns { past, on, fill } with fill 0 to 1. `currentFill` is the fill of the stage under way.
 */
export function stageBar(stage, { current, done = false, currentFill = 0.05 } = {}) {
  if (done) {
    const secs = stage.sections ?? [];
    const fill = secs.length ? answeredCount(secs) / secs.length : 1;
    return { past: secs.every((s) => isAnswered(s.status)), on: false, fill };
  }
  if (stage.n < current) return { past: true, on: false, fill: 1 };
  if (stage.n > current) return { past: false, on: false, fill: 0 };
  return { past: false, on: true, fill: Math.max(0, Math.min(1, currentFill)) };
}

/** "1 of 3 sections answered". */
export function tallyText(sections) {
  return `${answeredCount(sections)} of ${sections.length} sections answered`;
}

/**
 * Count a reveal's big number up from 0 to `to` over `ms`, easing out, calling `set` on each frame.
 * Lands at once under reduced motion or without requestAnimationFrame. Returns a cancel function.
 */
export function countUp(to, set, ms = 900) {
  const still = typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches;
  if (still || typeof requestAnimationFrame !== 'function') {
    set(to);
    return () => {};
  }
  const t0 = performance.now();
  let id = 0;
  const step = (t) => {
    const k = Math.min(1, (t - t0) / ms);
    set(Math.round(to * (1 - Math.pow(1 - k, 3))));
    if (k < 1) id = requestAnimationFrame(step);
  };
  id = requestAnimationFrame(step);
  return () => cancelAnimationFrame(id);
}
