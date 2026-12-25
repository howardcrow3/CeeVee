// Types for js/tb-icon.js (docs/ICONS.md).
export type IconWeight = 'regular' | 'duotone';
export const MEANINGS: Record<string, string>;
export function iconFor(kind: string | null | undefined, fallback?: string): string;
export function hasIcon(name: string): boolean;
export function iconPaths(name: string, weight?: IconWeight): ([string] | [string, number])[];
export function iconSvg(name: string, opts?: { weight?: IconWeight; size?: number; label?: string }): string;
export function iconNames(): string[];
