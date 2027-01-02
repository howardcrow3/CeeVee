/** Starting states for the usability tests. Each one is a full set of canned answers for the Tauri commands. */
import type { Fixtures } from './playwright-mock';

export type Persona = 'fresh' | 'componentsPresent' | 'signedOut' | 'signedIn' | 'licensed' | 'trialExpired';

const TERMS = '2026-11-15';

const job = (id: number, title: string, company: string) => ({
  id, title, company, location: 'Remote', state: 'new', score: 82, url: `https://example.com/jobs/${id}`, known: 2,
  fit: 'strong', why: 'Matches your job type and skills.', source: 'Greenhouse job board', found: '2026-12-14T10:00:00Z', watching: true, applied: false, pay: '$150k-$190k', pay_extras: 'bonus', pay_top: 190000
});

const application = (id: number, title: string, company: string, status: string) => ({
  id, title, company, url: null, status, applied_at: '2026-12-10', interview_at: '', deadline: '', follow_up_on: '',
  excitement: 3, origin: 'manual', review: 'confirmed', last_activity: '2026-12-12T10:00:00Z'
});

const question = (label: string, answer: string, more = {}) => ({ label, required: true, options: [], several: false, agreement: false, answer, unsupported: [], drafted: false, ...more });
const batchLine = (id: number, title: string, company: string, state: string, more = {}) => ({
  id, job_id: id, title, company, url: `https://example.com/jobs/${id}`, state, note: '', maybe_sent: false, questions: [], documents: [], ...more
});
/** One job in every state, so that each group and button on the batch page is walked. */
export const batchItems = [
  batchLine(1, 'Product Designer', 'Acme', 'review', {
    questions: [
      question('Why do you want to work at Acme?', 'I have designed maps for ten years.', { drafted: true, unsupported: ['ten years'] }),
      question('Do you need sponsorship?', 'No', { options: ['Yes', 'No'] })
    ],
    documents: [
      { id: 1, title: 'Resume: Acme, Product Designer', cover_letter: false, text: '' },
      { id: 2, title: 'Cover letter: Acme', cover_letter: true, text: 'Dear Acme,\n\nHello.' }
    ]
  }),
  batchLine(2, 'Design Lead', 'Globex', 'review', {
    questions: [question('I agree to the arbitration agreement', '', { options: ['yes'], agreement: true }), question('How did you hear about us?', '', { options: ['Friend', 'Other'], required: false }), question('Which languages do you speak?', 'French', { options: ['Dutch', 'English', 'French'], several: true })]
  }),
  batchLine(3, 'UX Writer', 'Hooli', 'needs_you', { note: 'The site wants you to sign in first.' }),
  batchLine(4, 'Researcher', 'Umbrella', 'needs_you', { note: 'CeeVee pressed Submit, but the site did not say the application went through.', maybe_sent: true }),
  batchLine(5, 'Art Director', 'Vandelay', 'approved'),
  batchLine(6, 'Illustrator', 'Stark', 'checking'),
  batchLine(7, 'Animator', 'Wayne', 'sent'),
  batchLine(8, 'Brand Designer', 'Initech', 'review', { questions: [question('Do you need sponsorship?', 'No', { options: ['Yes', 'No'] })] })
];

const fact = (text: string) => ({ text, job: 'Designer, Acme', years: '2019 to 2024' });
const interviewers = [{ id: 1, name: 'Dana Reed', role: 'Head of Design' }, { id: 2, name: 'Luis Ortega', role: '' }];
/** A guide with two interviewers, one of them named by an email and one added by hand. */
export const guide = {
  id: 2, job: 2, title: 'UX Researcher', company: 'Hooli', interview_at: '2099-01-12T10:00', ready: true, made_at: '2026-12-12T10:00:00Z',
  about: {
    summary: 'Hooli makes maps and search tools for phones. Delivery firms and cities use them.', site: 'https://hooli.com/', guessed: true, press: 'https://hooli.com/press',
    facts: [
      { kind: 'size', text: 'About 1,200 people work there.', quote: 'our 1,200 people', url: 'https://hooli.com/about' },
      { kind: 'products', text: 'A maps app and a search box for other apps.', quote: 'a maps app and a search box', url: '' }
    ]
  },
  news: {
    can_ask: false,
    items: [
      { say: 'Ask how the Austin office works with the research team.', story: { headline: 'Hooli opens an office in Austin', summary: 'The company opened a second office for its maps team.', date: '2026-12-02', kind: 'growth', sources: [{ title: 'Hooli grows in Texas', outlet: 'Austin Daily', url: 'https://news.example/austin', date: '2026-12-02' }, { title: 'A second home for Hooli', outlet: '', url: 'https://hooli.com/press/austin', date: '' }] } },
      { say: '', story: { headline: 'Hooli maps adds bus times', summary: 'The maps app now shows when the next bus comes.', date: '', kind: 'product', sources: [{ title: 'Bus times', outlet: 'Transit News', url: 'https://news.example/bus', date: '' }] } }
    ]
  },
  format: 'Video call, 60 minutes', opening: 'I have run research for maps used by two million people.', website: 'https://example.com/how-we-hire',
  steps: [
    { name: 'Recruiter call', detail: 'Half an hour by phone.', stage: 'done', source: 'email', quote: 'Thanks for the call today' },
    { name: 'Panel', detail: 'You meet two people from the team.', stage: 'next', source: 'email', quote: 'You will meet Dana Reed' },
    { name: 'Case study', detail: 'You present past work.', stage: 'later', source: 'website', quote: 'We ask you to present a project' },
    { name: 'Offer', detail: '', stage: 'later', source: 'guess', quote: '' }
  ],
  questions: [
    { question: 'Tell us about a study that changed a decision.', why: 'The posting asks for influence.', fact: fact('Ran 40 interviews that stopped a launch'), story: 'The stopped launch', answer: 'We were about to launch.', feedback: 'Say what happened after.' },
    { question: 'How do you choose a method?', why: 'The posting lists several.', fact: null, story: '', answer: '', feedback: '' }
  ],
  stories: [{ title: 'The stopped launch', tell: 'Start with what was about to go wrong.', fact: fact('Ran 40 interviews that stopped a launch') }],
  people: [
    { ...interviewers[0], from_email: true, asks: [{ person: 'Dana Reed', question: 'How does design work with research here?', why: 'Dana leads design.' }] },
    { ...interviewers[1], from_email: false, asks: [] }
  ],
  asks: [{ person: '', question: 'What would a good first three months look like?', why: 'It shows what they need.' }],
  day: [
    { title: 'The interview', lines: [{ main: 'Tue 12 Jan, 10:00', note: 'Video call, 60 minutes' }] },
    { title: 'Who you will meet', lines: [{ main: 'Dana Reed', note: 'Head of Design' }, { main: 'Luis Ortega', note: '' }] }
  ]
};

export function fixtures(persona: Persona): { fixtures: Fixtures; storage: Record<string, string> } {
  const installed = persona !== 'fresh';
  const signedIn = persona === 'signedIn' || persona === 'licensed';
  const licensed = persona === 'licensed';
  const expired = persona === 'trialExpired';
  const populated = signedIn || expired;
  const f: Fixtures = {
    app_info: { name: 'CeeVee', version: '0.2.3', schema_version: 37 },
    license_status: licensed
      ? { state: 'licensed', days_left: null, ends_at: null, key_hint: '…ABCD', seats: 2, read_only: false, note: null, store: false }
      : expired
        ? { state: 'expired', days_left: 0, ends_at: '2026-12-01', key_hint: null, seats: null, read_only: true, note: null, store: false }
        : { state: 'trial', days_left: 12, ends_at: '2026-12-27', key_hint: null, seats: null, read_only: false, note: null, store: false },
    pending_update: null,
    diagnostics: { version: '0.2.3', system: 'test', log_dir: '/tmp/logs', last_crash: null },
    analytics_status: { consent: 'granted', available: true },
    ai_settings: {
      settings: { engine: 'local', consented: false, hide_contact: false, cloud_features: [], chosen: false },
      features: [{ feature: 'chat', label: 'Chat', sends: 'Your messages', credits: 2, per: 'message' }],
      status: { plan: null, credits: null, out_until: null, no_plan: false, last: null, last_chat: null },
      licensed
    },
    ai_check: { ok: true, message: '' },
    ai_status: { plan: null, credits: null, out_until: null, no_plan: false, last: null, last_chat: null },
    model_status: { ram_gb: 16, id: 'local', name: 'Local model', size_mb: 5000, installed },
    model_progress: { running: false, downloaded_mb: 0, total_mb: 5000, error: '' },
    start_model_download: null,
    cancel_model_download: null,
    backup_status: { settings: { frequency: 'weekly', weekday: 0, dayOfMonth: 1, hour: 2, minute: 0, folder: null, keep: 5 }, lastAttempt: null, lastSuccess: null, lastBytes: null, lastError: null, nextRun: null, folder: '/tmp/backups', cloudService: null, backups: populated ? [{ name: 'ceevee-backup-2026-12-13-020000.db', path: '/tmp/backups/ceevee-backup-2026-12-13-020000.db', taken: '2026-12-13T02:00:00', bytes: 2400000 }] : [] },
    choose_backup_file: '/Volumes/Old/ceevee-backup-2026-11-01-020000.db',
    restore_backup: null,
    delete_all_data: null,
    ask_model: 'Open Settings, Backups, and press Restore beside the one you want.',
    open_at_login: true,
    set_open_at_login: false,
    export_document_docx: '/home/person/Documents/CeeVee/Letter.docx',
    feedback_available: true,
    feedback_email: 'help@example.com',
    google_available: true,
    list_mail_accounts: signedIn ? [{ id: 1, provider: 'google', address: 'person@example.com', last_synced_at: '2026-12-14T09:00:00Z' }] : [],
    list_inbox: [],
    list_application_choices: [],
    application_detail: {
      created_at: '2026-12-01T09:00:00Z',
      history: [{ from: null, to: 'draft', cause: 'manual', at: '2026-12-01T09:00:00Z' }],
      emails: [{ subject: 'Thanks for applying', from: 'Initech HR <hr@initech.example>', received_at: '2026-12-02T09:00:00Z', summary: 'They got it.', excerpt: 'We got it.', body: 'We got it. Someone will be in touch about next steps for the role soon.', direction: 'in', open_url: 'https://mail.google.com/mail/?authuser=x#all/t1' }],
      links: [{ label: 'Job posting', url: 'https://boards.greenhouse.io/initech/jobs/1' }],
      documents: [{ id: 7, kind: 'cover_letter', title: 'Cover letter: Initech' }]
    },
    list_found_jobs: [],
    confirm_all_found_jobs: 0,
    confirm_found_job: null,
    dismiss_found_job: null,
    move_found_job_to_network: null,
    sync_mail: null,
    unread_mail_count: 0,
    practice_notes: [],
    interview_guides: populated ? [2] : [],
    interview_guide: { guide, making: false },
    interview_guide_make: null,
    interview_guide_answer: null,
    interview_guide_feedback: 'Say what happened after.',
    interview_guide_people: interviewers,
    interview_guide_site: null,
    interview_guide_news: null,
    company_news: true,
    set_company_news: null,
    interview_google_calendar: null,
    interview_day_pdf: '/tmp/Hooli, the day.pdf',
    extension_status: { running: true, connected: 0, pending_id: '', pending_browser: '', last_seen_secs: null, store_url: 'https://example.com/store' },
    extension_open_store: null,
    mcp_status: { enabled: true, running: true, url: 'http://127.0.0.1:3333/mcp', token: 'tok', claude_code_command: 'claude mcp add ceevee', claude_desktop_config: '{}' },
    list_categories: populated ? [{ id: 1, name: 'Product design', titles: ['Product Designer'], keywords: [], locations: [], remote_ok: true, avoid: [], min_pay: 0, remote_only: false, active: true }] : [],
    list_jobs: populated ? [job(1, 'Senior Product Designer', 'Acme'), job(2, 'Design Lead', 'Globex')] : [],
    refresh_found_jobs: null,
    tidy_jobs: populated ? 3 : 0,
    suggest_job_types: populated ? [] : [{ name: 'Product Manager', title: 'product manager', why: 'Found in 3 jobs from your mail.' }],
    dismiss_job_type_suggestion: null,
    list_job_type_matches: populated ? [{ job: 1, job_type: 1 }] : [],
    list_applications: populated ? [application(1, 'Product Designer', 'Initech', 'applied'), application(2, 'UX Researcher', 'Hooli', 'interview')] : [],
    list_proposals: [],
    pending_approval_count: 0,
    batch_view: { items: populated ? batchItems : [], paused: false, waiting: '', per_day: 10, company_days: 30 },
    batch_add: { added: 1, left_out: [] },
    batch_remove: null,
    batch_answer: null,
    batch_approve: null,
    batch_retry: null,
    batch_mark_sent: null,
    batch_set_limits: null,
    batch_set_paused: null,
    list_companies: populated ? [{ id: 1, name: 'Acme', board: 'Greenhouse', note: null, capture_url: null, capture_system: null }] : [],
    list_job_boards: [],
    sheet_view: null,
    sheet_open: null,
    sheet_check: null,
    sheet_cancel: null,
    sheet_close: null,
    sheet_companies: [],
    sheet_add: { added: 0, existing: 0, blocked: 0, no_link: 0, message: 'Added 0 jobs.' },
    sheet_watch: [],
    sheet_set_columns: null,
    get_starter_feed: true,
    list_job_sites: [
      { source: 'dice', name: 'Dice', on: true, needs_sign_in: false, signed_in: false },
      { source: 'ziprecruiter', name: 'ZipRecruiter', on: true, needs_sign_in: false, signed_in: false },
      { source: 'indeed', name: 'Indeed', on: true, needs_sign_in: true, signed_in: false }
    ],
    set_job_site_on: null,
    get_auto_apply: false,
    set_auto_apply: null,
    connect_job_site: { source: 'indeed', name: 'Indeed', on: true, needs_sign_in: true, signed_in: true },
    cancel_job_site_sign_in: null,
    disconnect_job_site: { source: 'indeed', name: 'Indeed', on: true, needs_sign_in: true, signed_in: false },
    get_profile_view: populated
      ? { full_name: 'Pat Example', headline: 'Product designer', email: 'person@example.com', phone: '', location: 'Remote', summary: 'Designer.', links: [], experience: [], education: [], skills: ['Figma'] }
      : { full_name: '', headline: '', email: '', phone: '', location: '', summary: '', links: [], experience: [], education: [], skills: [] },
    profile_usage: [],
    get_profile_answers: [
      { id: 'work_authorization', label: 'Authorized to work in the United States', hint: '', options: ['Yes', 'No'], value: '' },
      { id: 'race', label: 'Race', hint: '', options: ['Asian', 'White', 'Prefer not to answer'], value: '' }
    ],
    save_profile_answers: [],
    list_documents: populated ? [{ id: 1, kind: 'resume', title: 'Base resume', for_job: false }] : [],
    network_progress: { goal: 5, this_week: 0, asked: 0, replied: 0, referred: 0, moves: [] },
    list_meetings: [],
    list_people: [],
    people_due: [],
    chat_history_load: { id: 1, turns: [] },
    chat_history_add: null,
    chat_history_new: null,
    chat_history_clear: null,
    // The data folder remembers acceptance; the wizard test personas start without it.
    terms_accepted_version: persona === 'fresh' || persona === 'componentsPresent' ? null : TERMS,
    accept_terms: null,
    open_info_page: null,
    open_license_page: null
  };
  const storage: Record<string, string> = {};
  // A fresh install has not accepted the terms; everyone else has.
  if (persona !== 'fresh') storage['ceevee.termsAccepted'] = TERMS;
  return { fixtures: f, storage };
}
