import { commands, type ApplicationLine, type JobLine } from './bindings';
import { statusLabel } from './applications';

export type Turn = { role: 'user' | 'assistant'; text: string };

export type ChatContext = {
  jobs: Pick<JobLine, 'title' | 'company' | 'score' | 'state'>[];
  applications: Pick<ApplicationLine, 'title' | 'company' | 'status'>[];
  jobTypes: { name: string; active: boolean }[];
  waiting: number;
};

const MAX_TURNS = 6;
const MAX_TURN_CHARS = 600;
const TOP_JOBS = 10;
const LISTED_APPLICATIONS = 10;

/** A short, factual summary of the search that goes in front of every question. */
export function contextSummary(c: ChatContext): string {
  const lines: string[] = [];
  const types = c.jobTypes.filter((t) => t.active).map((t) => t.name);
  if (types.length) lines.push(`Job types: ${types.join(', ')}.`);
  // With jobs already found, "no job types" would only confuse the answer.
  else if (c.jobs.length === 0) lines.push('No job types are set up yet.');
  const fresh = c.jobs.filter((j) => j.state !== 'saved').length;
  const saved = c.jobs.length - fresh;
  lines.push(`Jobs found: ${c.jobs.length} (${fresh} new, ${saved} saved).`);
  const top = [...c.jobs]
    .filter((j) => j.score != null)
    .sort((a, b) => (b.score ?? 0) - (a.score ?? 0))
    .slice(0, TOP_JOBS)
    .map((j) => `${j.title}${j.company ? ` at ${j.company}` : ''} (${Math.round(j.score ?? 0)}%)`);
  if (top.length) lines.push(`Best matches: ${top.join('; ')}.`);
  else if (c.jobs.length) lines.push(`Jobs: ${c.jobs.slice(0, TOP_JOBS).map((j) => `${j.title}${j.company ? ` at ${j.company}` : ''}`).join('; ')}.`);
  if (c.applications.length) {
    const counts = new Map<string, number>();
    for (const a of c.applications) counts.set(a.status, (counts.get(a.status) ?? 0) + 1);
    const parts = [...counts].map(([s, n]) => `${n} ${statusLabel(s).toLowerCase()}`);
    lines.push(`Applications: ${c.applications.length} (${parts.join(', ')}).`);
    const listed = c.applications
      .slice(0, LISTED_APPLICATIONS)
      .map((a) => `${a.title}${a.company ? ` at ${a.company}` : ''} (${statusLabel(a.status).toLowerCase()})`);
    lines.push(`Applications listed: ${listed.join('; ')}${c.applications.length > listed.length ? `; and ${c.applications.length - listed.length} more` : ''}.`);
  } else lines.push('No applications are tracked yet.');
  if (c.waiting > 0) lines.push(`${c.waiting} ${c.waiting === 1 ? 'item is' : 'items are'} waiting for approval.`);
  return lines.join('\n');
}

/** The short line under the composer saying what the assistant can see. */
export function contextChip(c: ChatContext): string {
  const j = c.jobs.length === 1 ? '1 job' : `${c.jobs.length} jobs`;
  const a = c.applications.length === 1 ? '1 application' : `${c.applications.length} applications`;
  return `Sees ${j}, ${a}`;
}

function clip(text: string): string {
  return text.length > MAX_TURN_CHARS ? `${text.slice(0, MAX_TURN_CHARS)}...` : text;
}

/** The full prompt: rules, what is known, the latest turns, then the new question. */
export function buildPrompt(summary: string, history: Turn[], message: string): string {
  const recent = history.slice(-MAX_TURNS).map((t) => `${t.role === 'user' ? 'Person' : 'CeeVee'}: ${clip(t.text)}`);
  return [
    'You are CeeVee, the assistant built into this person\'s job-search app. You are talking directly to them: say "you" and "your", never "the user" or "they". Be warm, plain and brief.',
    'Answer from the facts below and do not invent anything. When asked about jobs or applications, name the actual ones (title, company, match) in a short list instead of telling them to look in the app. If the facts do not have the answer, say so and say where in the app to look. Write the answer only, with no notes about your own reasoning.',
    'You cannot change anything in this answer. If asked to add or switch a job type, tell them to ask like "add a job type for product managers".',
    '',
    'Facts:',
    summary,
    '',
    ...(recent.length ? ['Conversation so far:', ...recent, ''] : []),
    `Person: ${clip(message)}`,
    'CeeVee:'
  ].join('\n');
}

/** What to say when a request fails because no model is installed or it stopped. */
export function friendlyError(e: string): { text: string; needsModel: boolean } {
  const noModel = /download the model/i.test(e);
  // With Turtle AI cloud chosen, the cloud's reason comes first and the model is the way out.
  const cloudDown = /local AI isn't installed/i.test(e);
  return { text: noModel ? 'The local AI is not installed yet.' : e, needsModel: noModel || cloudDown };
}

/** Starter questions, tailored to what exists. */
export function suggestions(c: ChatContext): string[] {
  const out: string[] = [];
  if (c.jobs.length > 0) out.push('Which jobs match me best?');
  if (c.applications.length > 0) out.push('How are my applications going?');
  if (c.waiting > 0) out.push('What is waiting for my approval?');
  out.push('What can you help me with?');
  return out;
}

/** What the person is looking at, appended to the facts so "this" has a meaning. */
export function focusLine(focus: string): string {
  const f = focus.trim();
  return f ? `\nThe person is looking at: ${f}` : '';
}

/** One job, described for the assistant. */
export function jobFocus(j: Pick<JobLine, 'title' | 'company' | 'score' | 'state'>): string {
  const at = j.company ? ` at ${j.company}` : '';
  const m = j.score != null ? `, ${Math.round(j.score)}% match` : '';
  return `the job ${j.title}${at} (${j.state}${m})`;
}

/** The facts the chat needs, read from the app. Empty when running outside it. */
export async function loadChatContext(): Promise<ChatContext> {
  const empty: ChatContext = { jobs: [], applications: [], jobTypes: [], waiting: 0 };
  try {
    const [j, a, c, w] = await Promise.all([commands.listJobs(), commands.listApplications(), commands.listCategories(), commands.pendingApprovalCount()]);
    return {
      jobs: j.status === 'ok' ? j.data : [],
      applications: a.status === 'ok' ? a.data : [],
      jobTypes: c.status === 'ok' ? c.data.map((x) => ({ name: x.name, active: x.active })) : [],
      waiting: w.status === 'ok' ? w.data : 0
    };
  } catch {
    return empty;
  }
}

/** True when the message asks CeeVee to change a job type, so it goes to the agent, not the plain Q&A. */
export function wantsAction(message: string): boolean {
  const m = message.toLowerCase();
  if (!/\bjob types?\b|\bsearch(es)? for\b|\blook(ing)? for\b/.test(m)) return false;
  return /\b(add|create|make|new|start|turn|switch|enable|disable|stop|pause|resume)\b/.test(m);
}

/** True when the message asks for a new job type, which is filled in on the Job types form so the person can check it before it is saved. */
export function wantsNewJobType(message: string): boolean {
  const m = message.toLowerCase();
  if (!wantsAction(message)) return false;
  if (/\b(turn|switch|enable|disable|stop|pause|resume)\b/.test(m)) return false;
  return /\b(add|create|make|new|start)\b/.test(m);
}

/** True when the message tells CeeVee something about the person for their profile: contact details,
 * headline, skills or links. It is filled in on the Profile page so the person can check it. */
export function wantsProfileUpdate(message: string): boolean {
  const m = message.toLowerCase();
  if (/\b(update|change|edit|fix|set)\b.{0,20}\b(my )?(profile|headline|summary|phone( number)?|email( address)?|location|name)\b/.test(m)) return true;
  if (/\bmy (phone( number)?|email( address)?|headline|linkedin|github|portfolio|website|current location) (is|are)\b/.test(m)) return true;
  if (/\b(add|include)\b.{0,40}\b(to|in) my (skills|profile)\b/.test(m)) return true;
  return /\bi (now )?(live in|am based in|moved to)\b/.test(m);
}

/** `job` or `school` when the message tells CeeVee about a job held or a school attended, which is
 * filled in on the Profile page's job or school form so the person can check it. */
export function profileEntryKind(message: string): 'job' | 'school' | null {
  const m = message.toLowerCase();
  if (/\bi (studied|graduated|earned|got) (a |an |my |from |at |with )?|\bmy (degree|bachelor'?s|master'?s|phd) (is|was)\b/.test(m) && /\b(degree|bachelor|master|phd|mba|university|college|studied|graduated|school)\b/.test(m)) return 'school';
  if (/\bi (have )?(worked|work|was employed|was a|was an|am a|am an) (as|at|for|a|an)\b/.test(m) || /\bi (just )?(started|joined|left|quit) (a |an |my )?(new )?(job|role|position|work)\b/.test(m)) return 'job';
  return null;
}

/** True when the person says they applied somewhere or asks to track an application; it is filled in on the Add application form. */
export function wantsNewApplication(message: string): boolean {
  const m = message.toLowerCase();
  return /\b(i (just )?(applied|sent (in )?(my|an) application)|(add|track|log|record) (an? |this |my )?(job )?application)\b/.test(m);
}

/** The link in a message that is asking to add, save or apply to a job, or that is only a link.
 * `null` for a question that merely mentions one. */
export function jobLinkIn(message: string): string | null {
  const m = message.match(/https?:\/\/[^\s<>"']+/i);
  if (!m) return null;
  const link = m[0].replace(/[.,;:!?)\]]+$/, '');
  const rest = message.replace(m[0], ' ').trim().toLowerCase();
  const asks = /\b(add|save|track|import|apply|applying|queue|here is|here's|this (job|role|posting|one))\b/.test(rest);
  return rest === '' || asks ? link : null;
}

/** What to show under a reply from the agent. */
export function actionNotes(did: string[], waiting: number): string[] {
  const notes = [...did];
  if (waiting > 0) notes.push(`${waiting} ${waiting === 1 ? 'change is' : 'changes are'} waiting for your approval`);
  return notes;
}

/** An answer without the model's reasoning: `<think>` blocks, and an unfinished one, are removed. */
export function stripThink(text: string): string {
  return text
    .replace(/<think>[\s\S]*?<\/think>/g, '')
    .replace(/<think>[\s\S]*$/, '')
    .replace(/^[\s\S]*?<\/think>/, '')
    .trim();
}
