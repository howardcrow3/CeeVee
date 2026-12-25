import type { AnalyticsView } from './bindings';

/** The terms step shows at first run, and again for anyone who has not accepted the current terms. */
export function shouldAsk(v: AnalyticsView | null): boolean {
  return v !== null && v.consent === 'unset';
}

/** What is and is not sent, in one place so the terms step, Settings and the privacy notice agree. */
export const sentSummary =
  'Once a day CeeVee sends anonymous usage statistics: which features were used, the app version, your operating system and your license type. Never your resume, jobs, email, chats, or anything that identifies you or this computer. If you ask CeeVee to follow a job site, it also sends that site\'s name, such as indeed.com, and how CeeVee handled it, never the full link or your searches.';

export const whyLine = 'We use them to keep CeeVee working well and to improve the features people use. They are part of how CeeVee works and cannot be turned off.';
