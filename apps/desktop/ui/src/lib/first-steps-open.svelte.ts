import type { OpenForm } from './first-steps';

/** A form the home page's step buttons asked the next page to open on arrival. */
export const opening = $state<{ form: OpenForm | '' }>({ form: '' });

/** True once, on the page that should open this form. */
export function takeOpen(form: OpenForm): boolean {
  if (opening.form !== form) return false;
  opening.form = '';
  return true;
}
