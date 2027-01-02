import { closeHelp } from './help-ui.svelte';

const KEY = 'ceevee.chatPane';

function read(): boolean {
  try {
    return localStorage.getItem(KEY) === 'open';
  } catch {
    return false;
  }
}

/** Whether the chat pane is open beside Jobs and Applications. Remembered between visits. */
export const chatPane = $state({ open: read() });

export function toggleChatPane() {
  chatPane.open = !chatPane.open;
  try {
    localStorage.setItem(KEY, chatPane.open ? 'open' : 'closed');
  } catch {
    // Storage can be blocked; the pane still works for this visit.
  }
}

const AUTO_KEY = 'ceevee.chatAutoOpened';

/** Open the chat pane the first time the AI becomes ready, so nobody has to switch it on. Later visits keep the person's choice. */
export function openChatOnce() {
  try {
    if (localStorage.getItem(AUTO_KEY)) return;
    localStorage.setItem(AUTO_KEY, '1');
  } catch {
    // Storage can be blocked; still open it for this visit.
  }
  if (!chatPane.open) toggleChatPane();
}

/** What the page on screen is about, so the chat panel can say so. Pages set it; leaving a page clears it. */
export const chatFocus = $state({ text: '' });

/** Open the panel for now, such as when a form that is filled in by chatting appears. Not remembered. */
export function showChatPane() {
  closeHelp();
  chatPane.open = true;
}
