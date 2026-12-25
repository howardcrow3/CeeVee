// Types for js/tb-go.js (docs/DESIGN-2.md, "Empty states and hints").
export const GO_EVENT: 'tb:navigate';
/** Where a link goes: a screen name, "Settings > Family", "Add account"; the app decides. */
export type GoTarget = string;
export function setGoHandler(fn: ((to: GoTarget) => void) | null): void;
export function goTo(to: GoTarget): void;
export function unlinkedActions(text: string, phrases: RegExp[], linked?: RegExp): string[];
