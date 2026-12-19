// Turtlebox icons (v0.12): helpers over js/tb-icons.js (Phosphor, MIT). Rules: docs/ICONS.md.
import { ICONS } from './tb-icons.js';

/** Meanings used across the apps, so the same thing always gets the same picture. */
export const MEANINGS = {
  // Accounts and assets
  checking: 'bank', savings: 'piggy-bank', cash: 'wallet', credit: 'credit-card', card: 'credit-card',
  investment: 'chart-line-up', brokerage: 'chart-line-up', retirement: 'island', '401k': 'island', ira: 'island',
  hsa: 'first-aid-kit', '529': 'graduation-cap', education: 'graduation-cap', crypto: 'coins', property: 'house',
  home: 'house', 'real estate': 'house', vehicle: 'car', auto: 'car', business: 'briefcase', other: 'wallet',
  // Debts
  loan: 'hand-coins', mortgage: 'house-line', student: 'graduation-cap', 'student loan': 'graduation-cap', 'auto loan': 'car', medical: 'first-aid',
  // Goals
  emergency: 'shield-check', travel: 'airplane-tilt', trip: 'airplane-tilt', vacation: 'island', car: 'car', house: 'house',
  wedding: 'diamond', baby: 'baby', gift: 'gift', pet: 'paw-print', renovation: 'paint-brush', 'pay down': 'trend-down', debt: 'trend-down',
  // Banks and status
  bank: 'bank', connected: 'plugs-connected', disconnected: 'plugs', syncing: 'arrows-clockwise',
};

/** The icon for a kind or name: exact meaning, then any meaning word inside the text, then `fallback`. */
export function iconFor(kind, fallback = 'wallet') {
  const k = String(kind ?? '').toLowerCase().trim();
  if (MEANINGS[k]) return MEANINGS[k];
  if (ICONS[k]) return k;
  const words = Object.keys(MEANINGS).sort((a, b) => b.length - a.length);
  for (const w of words) if (new RegExp(`\\b${w.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}\\b`).test(k)) return MEANINGS[w];
  return fallback;
}

/** True when the icon is bundled. */
export function hasIcon(name) {
  return Object.prototype.hasOwnProperty.call(ICONS, name);
}

/** The paths of an icon in a weight ('regular' or 'duotone'); unknown names draw a question mark. */
export function iconPaths(name, weight = 'regular') {
  const icon = ICONS[name] ?? ICONS.question;
  return weight === 'duotone' ? icon.d : icon.r;
}

/** An SVG string, for plain-DOM apps. `label` makes it an image with a name; without it, it is hidden from screen readers. */
export function iconSvg(name, { weight = 'regular', size = 16, label = '' } = {}) {
  const esc = (s) => String(s).replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]);
  const body = iconPaths(name, weight)
    .map(([d, o]) => `<path d="${d}"${o === undefined ? '' : ` opacity="${o}" class="tb-icon-duo"`}/>`)
    .join('');
  const a11y = label ? `role="img" aria-label="${esc(label)}"` : 'aria-hidden="true"';
  return `<svg class="tb-icon" viewBox="0 0 256 256" width="${size}" height="${size}" fill="currentColor" ${a11y}>${body}</svg>`;
}

export function iconNames() {
  return Object.keys(ICONS);
}
