import type { AiSettings_Serialize as AiSettings, CloudStatus_Serialize as CloudStatus, Credits, Feature, FeatureInfo, LastAnswer_Serialize as LastAnswer } from '$lib/bindings';

/** Requests above this many credits show their cost before anything is sent. */
export const COST_NOTE_FROM = 10;

/** Turtle AI for CeeVee, offered to accounts without Golden. Golden's Turtle AI covers CeeVee too. */
export const CEEVEE_PLAN = { monthly: '$4.97', yearly: '$49.97' } as const;

const number = new Intl.NumberFormat('en-US');

/** "1 Dec" from an ISO time; empty when it can't be read. */
export function shortDate(iso: string | null | undefined): string {
  if (!iso) return '';
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return '';
  return d.toLocaleDateString('en-GB', { day: 'numeric', month: 'short', timeZone: 'UTC' });
}

/** "about 40 credits a resume", for the per-feature list. */
export function costText(f: Pick<FeatureInfo, 'credits' | 'per'>): string {
  const word = f.credits === 1 ? 'credit' : 'credits';
  const a = /^[aeiou]/i.test(f.per) ? 'an' : 'a';
  return `about ${f.credits} ${word} ${a} ${f.per}`;
}

/** "312 of 1,000 used · resets 1 Dec". */
export function meterText(c: Credits): string {
  const reset = shortDate(c.resetsAt);
  return `${number.format(c.used)} of ${number.format(c.limit)} used${reset ? ` · resets ${reset}` : ''}`;
}

/** Whole-number percent of credits used, 0 to 100. */
export function meterPercent(c: Credits): number {
  if (c.limit <= 0) return 100;
  return Math.max(0, Math.min(100, Math.round((c.used / c.limit) * 100)));
}

/** The warning at 80% and at 100% of the month's credits; empty below 80%. */
export function creditWarning(c: Credits | null | undefined): string {
  if (!c || c.limit <= 0) return '';
  const reset = shortDate(c.resetsAt);
  if (c.used >= c.limit) return `Cloud credits are used up until${reset ? ` ${reset}` : ' next month'}. AI uses this computer until then.`;
  if (c.used / c.limit >= 0.8)
    return `You've used ${number.format(c.used)} of ${number.format(c.limit)} cloud credits. When they run out, AI uses this computer until they reset${reset ? ` on ${reset}` : ' next month'}.`;
  return '';
}

export function planName(plan: string | null | undefined): string {
  switch (plan) {
    case 'turtle-ai':
      return 'Turtle AI';
    case 'turtle-ai-ceevee':
      return 'Turtle AI for CeeVee';
    case 'trial':
    case 'trial-install':
      return 'Free trial credits';
    default:
      return '';
  }
}

/** Show the add-on offer: no plan at all, or only the trial. */
export function offerAddOn(s: CloudStatus): boolean {
  return s.no_plan || s.plan === 'trial' || s.plan === 'trial-install';
}

/** Switch one feature between this computer and the cloud. Returns new settings. */
export function setFeature(s: AiSettings, feature: Feature, cloud: boolean): AiSettings {
  const rest = s.cloud_features.filter((f) => f !== feature);
  return { ...s, cloud_features: cloud ? [...rest, feature] : rest };
}

/** True when this feature's next request is meant for the cloud. */
export function usesCloud(s: AiSettings, feature: Feature): boolean {
  return s.engine === 'cloud' && s.consented && s.cloud_features.includes(feature);
}

/** "Uses about 40 cloud credits." before a big request goes to the cloud; empty otherwise. */
export function costNote(s: AiSettings | null, info: FeatureInfo | undefined): string {
  if (!s || !info || !usesCloud(s, info.feature) || info.credits <= COST_NOTE_FROM) return '';
  return `Uses about ${info.credits} Turtle AI cloud credits.`;
}

/** The cloud can answer: chosen and agreed to. No license is needed: the trial has its own free credits. */
export function cloudReady(s: AiSettings | null): boolean {
  return s?.engine === 'cloud' && s.consented;
}

/** The AI setup step is done: the cloud ready to answer, or the local model installed. */
export function aiStepDone(s: AiSettings | null, modelInstalled: boolean): boolean {
  return cloudReady(s) || modelInstalled;
}

/** The line under an answer: where it came from and, for the cloud, what was sent and its cost. */
export function answerNote(last: LastAnswer | null | undefined): string {
  if (!last) return '';
  if (last.fallback) return last.message;
  if (!last.cloud) return '';
  const cost = last.credits === 1 ? '1 credit' : `${last.credits} credits`;
  return `Turtle AI cloud · ${cost} · Sent: ${last.sent.charAt(0).toLowerCase()}${last.sent.slice(1)}`;
}

/** The chip in the chat composer. */
export function engineLabel(s: AiSettings | null): string {
  return s && usesCloud(s, 'chat') ? 'Turtle AI cloud' : 'On this computer';
}
