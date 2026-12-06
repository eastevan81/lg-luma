const element = (id) => document.getElementById(id);
const status = element('status');
let busy = false;

function message(text, error = false) {
  status.textContent = text;
  status.classList.toggle('error', error);
}

function show(config) {
  element('ha_url').value = config.ha_url;
  element('ha_token').value = '';
  element('ha_token').placeholder = config.ha_token_set
    ? 'Stored on the TV · paste to replace'
    : 'Paste the token';
  element('webdav_url').value = config.webdav_url;
  element('webdav_username').value = config.webdav_username;
  element('webdav_password').value = '';
  element('webdav_password').placeholder = config.webdav_password_set
    ? 'Stored on the TV · type to replace'
    : 'Enter the password';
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

async function save(extra = {}) {
  if (busy) return;
  busy = true;
  message('Saving…');
  const body = {
    ha_url: element('ha_url').value,
    ha_token: element('ha_token').value,
    webdav_url: element('webdav_url').value,
    webdav_username: element('webdav_username').value,
    webdav_password: element('webdav_password').value,
    ...extra,
  };
  try {
    const response = await fetch('save', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(body),
    });
    const result = await response.json();
    if (!response.ok) throw new Error(result.error || 'The TV could not save this.');
    show(result);
    message('Saved. Your TV is checking the connection now.');
  } catch (error) {
    message(
      error instanceof TypeError
        ? 'The connection was lost. Keep the TV dialog open and try again.'
        : error.message,
      true,
    );
  } finally {
    busy = false;
  }
}

element('form').addEventListener('submit', (event) => {
  event.preventDefault();
  save();
});
element('clear_ha').addEventListener('click', () => save({ clear_ha: true }));
element('clear_webdav').addEventListener('click', () => save({ clear_webdav: true }));
load();
