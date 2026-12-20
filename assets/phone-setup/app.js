const element = (id) => document.getElementById(id);
const status = element('status');
let busy = false;

function message(text, error = false) {
  status.textContent = text;
  status.classList.toggle('error', error);
}

function show(config) {
  element('webdav_url').value = config.webdav_url;
  element('webdav_username').value = config.webdav_username;
  element('webdav_password').value = '';
  element('webdav_password').placeholder = config.webdav_password_set
    ? 'Stored on the TV · type to replace'
    : 'Enter the password';
}

// One line per service: ✓ or ✗ and what the TV found. `null` means it is not set up.
function result(id, check, label) {
  const line = element(id);
  line.classList.remove('ok', 'fail');
  if (!check) {
    line.textContent = '';
    return;
  }
  line.textContent = `${check.ok ? '✓' : '✗'} ${label}: ${check.message}`;
  line.classList.add(check.ok ? 'ok' : 'fail');
}

function clearResults() {
  result('nas_check', null);
}

async function load() {
  try {
    const response = await fetch('config.json', { cache: 'no-store' });
    if (!response.ok) throw new Error();
    show(await response.json());
  } catch {
    message('Could not load the current setup. Keep the TV dialog open and reload.', true);
  }
}

function setBusy(value) {
  busy = value;
  for (const id of ['save', 'test', 'clear_webdav']) element(id).disabled = value;
}

async function send(route, extra = {}) {
  if (busy) return;
  setBusy(true);
  clearResults();
  message(route === 'save' ? 'Saving and checking the connection…' : 'Checking the connection…');
  const body = {
    webdav_url: element('webdav_url').value,
    webdav_username: element('webdav_username').value,
    webdav_password: element('webdav_password').value,
    ...extra,
  };
  try {
    const response = await fetch(route, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(body),
    });
    const reply = await response.json();
    if (!response.ok) throw new Error(reply.error || 'The TV could not do this.');
    const checks = reply.checks || {};
    result('nas_check', checks.nas, 'NAS');
    const failed = Boolean(checks.nas && !checks.nas.ok);
    if (reply.saved) {
      show(reply);
      message(failed ? 'Saved, but a connection did not work. See above.' : 'Saved.', failed);
    } else {
      message(
        failed
          ? 'Not saved. A connection did not work. See above.'
          : 'Works. Press Save to keep it.',
        failed,
      );
    }
  } catch (error) {
    message(
      error instanceof TypeError
        ? 'The connection was lost. Keep the TV dialog open and try again.'
        : error.message,
      true,
    );
  } finally {
    setBusy(false);
  }
}

for (const button of document.querySelectorAll('button.reveal')) {
  button.addEventListener('click', () => {
    const input = element(button.dataset.for);
    const visible = input.type === 'password';
    input.type = visible ? 'text' : 'password';
    button.textContent = visible ? 'Hide' : 'Show';
    button.setAttribute('aria-pressed', String(visible));
  });
}

element('form').addEventListener('submit', (event) => {
  event.preventDefault();
  send('save');
});
element('test').addEventListener('click', () => send('test'));
element('clear_webdav').addEventListener('click', () => send('save', { clear_webdav: true }));
load();
