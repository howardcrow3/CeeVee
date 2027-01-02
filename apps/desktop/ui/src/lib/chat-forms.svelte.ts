import type { FormTurn, FormUpdate } from './formchat';

/** A form on the page that the chat panel can fill in. Pages register it while the form is on screen. */
export type ChatForm = {
  id: number;
  form: string;
  values: () => Record<string, unknown>;
  onfill: (update: FormUpdate) => void;
  intro: string;
  placeholder: string;
  opening?: () => string;
  followUp?: (update: FormUpdate) => string | null;
  chips: string[];
  remember: boolean;
  /** Some "forms" are a document being rewritten: this runs the message and returns what CeeVee says. */
  handle?: (text: string) => Promise<string>;
};

/** What each form is called in the panel's "Filling in" line. */
export const formLabels: Record<string, string> = {
  profile: 'your profile',
  profile_job: 'a job in your profile',
  profile_school: 'a school in your profile',
  add_job: 'a job',
  application: 'an application',
  job_type: 'a job type',
  company: 'a company to watch',
  interviewers: 'the people you will meet',
  document: 'this document',
  reply_draft: 'your reply draft'
};

export const chatForms = $state<{ list: ChatForm[]; turns: Record<string, FormTurn[]>; pending: { id: number; text: string } | null }>({ list: [], turns: {}, pending: null });

let nextId = 1;

/** Put a form in front of the chat panel. Returns the way to take it away again. */
export function registerChatForm(spec: Omit<ChatForm, 'id'>): { id: number; stop: () => void } {
  const id = nextId++;
  chatForms.list = [...chatForms.list, { ...spec, id }];
  return {
    id,
    stop: () => {
      chatForms.list = chatForms.list.filter((f) => f.id !== id);
      if (!spec.remember) delete chatForms.turns[spec.form];
    }
  };
}

/** Say something to a form, as if typed in the panel. */
export function sendToForm(id: number, text: string) {
  chatForms.pending = { id, text };
}

export const activeChatForm = (): ChatForm | undefined => chatForms.list[chatForms.list.length - 1];
