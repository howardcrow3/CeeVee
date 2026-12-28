// The page that opens once, right after the extension is installed: get the app, then connect it.
/* global chrome, browser, CeeVeeLib */
const api = typeof browser !== 'undefined' ? browser : chrome;
const $ = (id) => document.getElementById(id);
const ask = (m) => new Promise((resolve) => api.runtime.sendMessage(m, (r) => resolve(r || {})));

$('get').href = CeeVeeLib.getAppUrl('welcome');

function render(state) {
  const app = state !== 'no_app';
  $('step-app').className = app ? 'done' : '';
  $('step-connect').className = state === 'connected' ? 'done' : '';
  $('app-act').hidden = app;
  $('connect-act').hidden = state !== 'not_paired';
  $('connect-text').textContent =
    state === 'waiting' ? 'Now approve this browser in the CeeVee app.'
    : state === 'connected' ? 'This browser is connected.'
    : 'Once CeeVee is open, press Connect here and approve this browser in the app.';
  $('status').textContent = state === 'connected' ? 'You are ready. You can close this page.' : '';
}

/** Keep looking until connected, but only while the person can see this page. */
async function refresh() {
  if (!document.hidden) {
    const r = await ask({ type: 'status' });
    const state = (r.ok && r.ok.state) || 'no_app';
    render(state);
    if (state === 'connected') return;
  }
  setTimeout(refresh, 2000);
}

$('connect').onclick = async () => {
  render('waiting');
  await ask({ type: 'pair' });
};

refresh();
