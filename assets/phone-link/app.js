const element = (id) => document.getElementById(id);
const status = element('status');
let data = { notes: [], lines: [], settings: [], girlfriend: false };
let editing = false;

function message(text, error = false) {
  status.textContent = text;
  status.classList.toggle('error', error);
}

async function send(body, done) {
  try {
    const response = await fetch('action', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(body),
    });
    if (!response.ok) {
      const reply = await response.json().catch(() => ({}));
      throw new Error(reply.error || 'The TV did not accept that.');
    }
    if (done) message(done);
    setTimeout(load, 400);
  } catch (error) {
    message(error.message || 'Could not reach the TV. Is it on?', true);
  }
}

function button(label, action, className = 'secondary') {
  const node = document.createElement('button');
  node.type = 'button';
  node.className = className;
  node.textContent = label;
  node.addEventListener('click', action);
  return node;
}

function when(seconds) {
  return new Date(seconds * 1000).toLocaleString([], {
    weekday: 'short',
    hour: '2-digit',
    minute: '2-digit',
  });
}

function showNotes() {
  const list = element('note_list');
  list.replaceChildren();
  if (!data.notes.length) {
    const empty = document.createElement('li');
    empty.textContent = 'No notes on the TV.';
    list.append(empty);
  }
  for (const note of data.notes) {
    const item = document.createElement('li');
    const body = document.createElement('div');
    body.className = 'body';
    body.textContent = note.text;
    const info = document.createElement('small');
    info.textContent = note.pinned ? 'Kept on screen' : `Until ${when(note.expires)}`;
    body.append(info);
    item.append(
      body,
      button(note.pinned ? 'Unpin' : 'Pin', () =>
        send({ action: 'pin_note', id: note.id, pinned: !note.pinned }),
      ),
      button('Delete', () => send({ action: 'delete_note', id: note.id }, 'Deleted.'), 'danger'),
    );
    list.append(item);
  }
}

function showLines() {
  const list = element('line_list');
  list.replaceChildren();
  data.lines.forEach((line, index) => {
    const item = document.createElement('li');
    const body = document.createElement('div');
    body.className = 'body';
    body.textContent = line.title;
    if (line.subtitle) {
      const second = document.createElement('small');
      second.textContent = line.subtitle;
      body.append(second);
    }
    item.append(
      body,
      button('Delete', () => send({ action: 'delete_line', index }, 'Deleted.'), 'danger'),
    );
    list.append(item);
  });
}

function showSettings() {
  if (editing) return;
  const root = element('setting_list');
  root.replaceChildren();
  let group = '';
  for (const setting of data.settings) {
    if (setting.group !== group) {
      group = setting.group;
      const title = document.createElement('div');
      title.className = 'group';
      title.textContent = group;
      root.append(title);
    }
    const row = document.createElement('label');
    row.className = 'setting';
    const name = document.createElement('span');
    name.textContent = setting.label;
    row.append(name);
    const change = (value) => send({ action: 'setting', key: setting.key, value }, 'Saved.');
    if (setting.kind === 'toggle') {
      const input = document.createElement('input');
      input.type = 'checkbox';
      input.checked = setting.value === true;
      input.addEventListener('change', () => change(input.checked));
      row.className = 'setting switch';
      row.append(input);
    } else if (setting.kind === 'choice') {
      const select = document.createElement('select');
      setting.options.forEach((option, index) => {
        const node = document.createElement('option');
        node.value = String(index);
        node.textContent = option.label;
        node.selected = JSON.stringify(option.value) === JSON.stringify(setting.value);
        select.append(node);
      });
      select.addEventListener('change', () => change(setting.options[Number(select.value)].value));
      row.append(select);
    } else {
      const input = document.createElement('input');
      input.type = 'text';
      input.maxLength = setting.limit;
      input.value = setting.value || '';
      input.addEventListener('focus', () => (editing = true));
      input.addEventListener('blur', () => {
        editing = false;
        if (input.value !== (setting.value || '')) change(input.value);
      });
      row.append(input);
    }
    root.append(row);
  }
}

async function load() {
  try {
    const response = await fetch('state.json', { cache: 'no-store' });
    if (!response.ok) throw new Error();
    data = await response.json();
    showNotes();
    showLines();
    showSettings();
  } catch {
    message('Could not reach the TV. Is it on and Luma open?', true);
  }
}

for (const tab of document.querySelectorAll('[data-tab]')) {
  tab.addEventListener('click', () => {
    for (const other of document.querySelectorAll('[data-tab]')) {
      const selected = other === tab;
      other.setAttribute('aria-selected', String(selected));
      element(other.dataset.tab).hidden = !selected;
    }
    message('');
  });
}

element('note_pinned').addEventListener('change', () => {
  element('hours_field').hidden = element('note_pinned').checked;
});

element('note_form').addEventListener('submit', (event) => {
  event.preventDefault();
  const text = element('note_text').value.trim();
  if (!text) return message('Write a note first.', true);
  send(
    {
      action: 'add_note',
      text,
      pinned: element('note_pinned').checked,
      hours: Number(element('note_hours').value),
    },
    'Sent to the TV.',
  );
  element('note_text').value = '';
});

element('line_form').addEventListener('submit', (event) => {
  event.preventDefault();
  const title = element('line_title').value.trim();
  if (!title) return message('Write the first line.', true);
  send(
    { action: 'add_line', title, subtitle: element('line_subtitle').value.trim() },
    'Added.',
  );
  element('line_title').value = '';
  element('line_subtitle').value = '';
});

// Greetings: a whole style is edited on the phone, then saved to the TV in one go.
const greeting = { all: null, style: 'nice', lines: [], category: '', focused: null, changed: false };
const categoryNames = {
  clear_nice: 'Sunny', chilly: 'Chilly', cold: 'Cold', frost: 'Frost', hot: 'Hot', cloudy: 'Grey',
  rain: 'Rain', thunder: 'Storm', snow: 'Snow', wind: 'Windy', fog: 'Fog', night: 'Night',
  still: 'Still the same', change: 'Weather change', any: 'Any weather',
};
const escape = (text) =>
  text.replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]);
function formatted(text) {
  const name = (data.name || '').trim() || 'you';
  return escape(text.replaceAll('{name}', name))
    .replace(/\*\*(.+?)\*\*/g, '<b>$1</b>')
    .replace(/\*(.+?)\*/g, '<span class="accent">$1</span>');
}
function preview(line) {
  const box = element('greeting_preview');
  box.querySelector('.preview-title').innerHTML = line ? formatted(line.title) : '';
  box.querySelector('.preview-subtitle').innerHTML = line ? formatted(line.subtitle || '') : '';
}

async function loadGreetings() {
  try {
    const response = await fetch('greetings.json', { cache: 'no-store' });
    if (!response.ok) throw new Error();
    greeting.all = await response.json();
    const select = element('greeting_category');
    select.replaceChildren();
    for (const key of greeting.all.categories) {
      const option = document.createElement('option');
      option.value = key;
      option.textContent = categoryNames[key] || key;
      select.append(option);
    }
    pickStyle(greeting.style);
  } catch {
    message('Could not read the greetings from the TV.', true);
  }
}

function pickStyle(style) {
  greeting.style = style;
  greeting.changed = false;
  const entry = greeting.all.styles[style];
  greeting.lines = entry.lines.map((line) => ({ ...line, tags: [...(line.tags || [])] }));
  element('greeting_reset').hidden = !entry.custom;
  const used = new Set(greeting.lines.map((line) => line.category));
  const select = element('greeting_category');
  for (const option of select.options) option.hidden = !used.has(option.value) && style !== 'love';
  if (!used.has(select.value)) select.value = [...used][0] || 'any';
  greeting.category = select.value;
  showGreetings();
}

function showGreetings() {
  const list = element('greeting_list');
  list.replaceChildren();
  const lines = greeting.lines.filter((line) => line.category === greeting.category);
  if (!lines.length) {
    const empty = document.createElement('li');
    empty.textContent = 'No lines for this weather yet.';
    list.append(empty);
  }
  for (const line of lines) {
    const item = document.createElement('li');
    item.classList.toggle('hidden-line', line.hidden);
    const field = (key, placeholder) => {
      const input = document.createElement('input');
      input.type = 'text';
      input.maxLength = 90;
      input.placeholder = placeholder;
      input.value = line[key] || '';
      input.addEventListener('focus', () => {
        greeting.focused = input;
        preview(line);
      });
      input.addEventListener('input', () => {
        line[key] = input.value;
        greeting.changed = true;
        preview(line);
      });
      return input;
    };
    item.append(field('title', 'First line'), field('subtitle', 'Second line'));
    const row = document.createElement('div');
    row.className = 'row';
    if (greeting.style === 'love') {
      for (const tag of greeting.all.tags) {
        const chip = button(tag, () => {
          line.tags = line.tags.includes(tag) ? line.tags.filter((t) => t !== tag) : [...line.tags, tag];
          chip.setAttribute('aria-pressed', String(line.tags.includes(tag)));
          greeting.changed = true;
        }, 'chip');
        chip.setAttribute('aria-pressed', String(line.tags.includes(tag)));
        row.append(chip);
      }
    }
    row.append(
      button(line.hidden ? 'Show' : 'Hide', () => {
        line.hidden = !line.hidden;
        greeting.changed = true;
        showGreetings();
      }),
      button('Delete', () => {
        greeting.lines.splice(greeting.lines.indexOf(line), 1);
        greeting.changed = true;
        showGreetings();
      }, 'danger'),
    );
    item.append(row);
    list.append(item);
  }
}

element('greeting_style').addEventListener('change', (event) => {
  if (greeting.changed && !confirm('Leave without saving these changes?')) {
    event.target.value = greeting.style;
    return;
  }
  pickStyle(event.target.value);
});
element('greeting_category').addEventListener('change', (event) => {
  greeting.category = event.target.value;
  showGreetings();
});
element('greeting_add').addEventListener('click', () => {
  greeting.lines.push({ category: greeting.category, title: '', subtitle: '', tags: [], hidden: false });
  greeting.changed = true;
  showGreetings();
  const inputs = element('greeting_list').querySelectorAll('input[type=text]');
  inputs[inputs.length - 2]?.focus();
});
element('greeting_save').addEventListener('click', async () => {
  const lines = greeting.lines.filter((line) => line.title.trim());
  await send({ action: 'set_greetings', style: greeting.style, lines }, 'Saved to the TV.');
  greeting.changed = false;
  setTimeout(loadGreetings, 600);
});
element('greeting_reset').addEventListener('click', async () => {
  if (!confirm('Go back to the original lines of this style? Your edits are lost.')) return;
  await send({ action: 'reset_greetings', style: greeting.style }, 'Back to the original lines.');
  setTimeout(loadGreetings, 600);
});
for (const tool of document.querySelectorAll('#greeting_tools button')) {
  // Keeps the text field focused while tapping a tool.
  tool.addEventListener('pointerdown', (event) => event.preventDefault());
  tool.addEventListener('click', () => {
    const input = greeting.focused;
    if (!input) return message('Tap into a line first.', true);
    const [start, end] = [input.selectionStart, input.selectionEnd];
    const text = input.value;
    const insert = tool.dataset.insert;
    const wrap = tool.dataset.wrap;
    input.value = insert
      ? text.slice(0, start) + insert + text.slice(end)
      : text.slice(0, start) + wrap + text.slice(start, end) + wrap + text.slice(end);
    const caret = insert ? start + insert.length : end + wrap.length * 2;
    input.setSelectionRange(caret, caret);
    input.dispatchEvent(new Event('input'));
  });
}

load();
loadGreetings();
setInterval(load, 10000);
