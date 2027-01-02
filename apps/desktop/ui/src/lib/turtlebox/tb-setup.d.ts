// Types for js/tb-setup.js (docs/ONBOARDING.md).

export type SectionStatus = 'found' | 'open' | 'none' | 'later' | 'done';
export type SectionAnswer = 'none' | 'later' | 'done';

export interface SetupSection {
  key: string;
  title: string;
  /** One line about it, shown as the title's tooltip. */
  detail?: string;
  status: SectionStatus;
  /** What starting it does, for the Start button's accessible name ("Add statements"). */
  action?: string;
}

export interface SetupStage<S extends SetupSection = SetupSection> {
  n: number;
  title: string;
  sections?: S[];
}

export const SECTION_STATUSES: SectionStatus[];
export const ANSWER_TEXT: Record<SectionStatus, string>;
export function answerText(status: SectionStatus, overrides?: Partial<Record<SectionStatus, string>>): string;
export function isAnswered(status: SectionStatus): boolean;
export function isChecked(status: SectionStatus): boolean;
export function answeredCount(sections: SetupSection[]): number;
export function nextOpen<S extends SetupSection>(sections: S[]): S | null;
export function stageFill(at: number, steps: number): number;
export function stageBar(stage: SetupStage, opts: { current: number; done?: boolean; currentFill?: number }): { past: boolean; on: boolean; fill: number };
export function tallyText(sections: SetupSection[]): string;
/** Count a reveal's big number up to `to`; lands at once under reduced motion. Returns cancel. */
export function countUp(to: number, set: (n: number) => void, ms?: number): () => void;
