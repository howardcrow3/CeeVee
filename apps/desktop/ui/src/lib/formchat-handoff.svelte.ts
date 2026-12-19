/** A message from the main chat waiting to be filled into a form on another page. */
export const handoff = $state({ form: '', message: '' });

/** Take the waiting message for a form, if there is one. */
export function takeHandoff(form: string): string {
  if (handoff.form !== form) return '';
  const m = handoff.message;
  handoff.form = '';
  handoff.message = '';
  return m;
}
