/* global chrome, browser, CeeVeeLib */
const api = typeof browser !== 'undefined' ? browser : chrome;
const msg = document.getElementById('msg');
const connect = document.getElementById('connect');
const fill = document.getElementById('fill');
const get = document.getElementById('get');
const have = document.getElementById('have');
get.href = CeeVeeLib.getAppUrl('popup');

const TEXT = {
  no_app: 'CeeVee fills out job applications for you, using the CeeVee app on your computer. Get the app to start. It is free for 14 days.',
  not_paired: 'Not connected yet. Press the button, then approve this browser in the CeeVee app.',
  waiting: 'Waiting for you to approve this browser in the CeeVee app…',
  connected: 'Connected. On a job application page, press “Fill with CeeVee” at the bottom right. No button there? Press this:'
};

function ask(m) {
  return new Promise((resolve) => api.runtime.sendMessage(m, (r) => resolve(r || {})));
}

function render(state) {
  msg.textContent = TEXT[state] || TEXT.no_app;
  get.hidden = have.hidden = state !== 'no_app';
  connect.hidden = state !== 'not_paired';
  fill.hidden = state !== 'connected';
}

async function refresh() {
  const r = await ask({ type: 'status' });
  const state = (r.ok && r.ok.state) || 'no_app';
  render(state);
  // The person may open the app while this is showing.
  if (state === 'no_app') setTimeout(refresh, 2000);
}

connect.onclick = async () => {
  render('waiting');
  const r = await ask({ type: 'pair' });
  render((r.ok && r.ok.state) || 'not_paired');
};

/** Put the fill button on the page in front of the person, for company sites CeeVee does not know. */
fill.onclick = async () => {
  try {
    const [tab] = await api.tabs.query({ active: true, currentWindow: true });
    const target = { tabId: tab.id, allFrames: true };
    await api.scripting.executeScript({ target, files: ['lib.js', 'choices.js', 'content.js'] });
    const found = await api.scripting.executeScript({ target, func: () => globalThis.CeeVeeFill.show() });
    if (found.some((r) => r.result)) window.close();
    else msg.textContent = 'There is no form on this page yet. Open the application, then press this again.';
  } catch {
    msg.textContent = 'Your browser does not let CeeVee work on this page.';
  }
};

refresh();
