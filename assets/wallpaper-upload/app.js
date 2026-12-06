import { cropRect, outputSize, panPosition } from './crop.js';
import { loadStoragePath } from './storage.js';

const element = (id) => document.getElementById(id);
const file = element('file');
const picker = element('picker');
const editor = element('editor');
const canvas = element('preview');
const zoom = element('zoom');
const status = element('status');
let image;
let loading = 0;
let drag;
let busy = false;
let horizontal = 0.5;
let vertical = 0.5;

const storageReady = loadStoragePath(fetch).catch(() => {
  element('storage-path').textContent = 'Storage path unavailable';
  return null;
});
storageReady.then((path) => {
  if (path) element('storage-path').textContent = path;
});

function message(text, error = false) {
  status.textContent = text;
  status.classList.toggle('error', error);
}

function crop() {
  return cropRect(image.width, image.height, Number(zoom.value), horizontal, vertical);
}

function draw(target = canvas, region = image && crop()) {
  if (!image) return;
  const { x, y, w, h } = region;
  if (target === canvas) {
    const [width, height] = outputSize(region);
    element('ratio').textContent = `JPEG · ${width} × ${height}`;
  }
  const context = target.getContext('2d', { alpha: false });
  context.fillStyle = '#17191c';
  context.fillRect(0, 0, target.width, target.height);
  context.drawImage(image, x, y, w, h, 0, 0, target.width, target.height);
}

async function open(selected) {
  if (!['image/jpeg', 'image/png', 'image/webp'].includes(selected.type))
    throw new Error(`${selected.name}: choose a JPEG, PNG or WebP image.`);
  if (selected.size > 16 * 1024 * 1024)
    throw new Error(`${selected.name}: choose an image smaller than 16 MiB.`);
  const next = await createImageBitmap(selected, { imageOrientation: 'from-image' });
  if (!next.width || !next.height || next.width * next.height > 32_000_000) {
    next.close();
    throw new Error(`${selected.name}: choose an image with at most 32 megapixels.`);
  }
  return next;
}

/// The cropped picture as a JPEG at 4K when the photo is large enough, else 1080p.
async function encode(source, region) {
  const [width, height] = outputSize(region);
  const output = document.createElement('canvas');
  output.width = width;
  output.height = height;
  const previous = image;
  image = source;
  draw(output, region);
  image = previous;
  const blob = await new Promise((resolve) => output.toBlob(resolve, 'image/jpeg', 0.92));
  output.width = output.height = 0;
  if (!blob) throw new Error('The image could not be prepared. Try another photo.');
  return blob;
}

async function send(blob, signal) {
  const token = location.pathname.split('/')[1];
  const response = await fetch('upload', {
    method: 'POST',
    headers: { 'Content-Type': 'image/jpeg', 'X-Luma-Upload': token },
    body: blob,
    signal,
  });
  const result = await response.json();
  if (!response.ok) throw new Error(result.error || 'The TV could not save this background.');
}

function succeeded(destination, count) {
  element('success-text').textContent =
    count > 1 ? `${count} backgrounds were uploaded to` : 'Your background was uploaded to';
  element('success-path').textContent = destination;
  editor.hidden = true;
  picker.hidden = true;
  element('success').hidden = false;
  element('storage-footer').hidden = true;
}

/// Several pictures: each is centred and uploaded in turn, without the editor.
async function uploadMany(files) {
  const destination = await storageReady;
  if (!destination) {
    message('Could not read the TV storage path. Close and reopen this dialog.', true);
    return;
  }
  busy = true;
  file.disabled = true;
  let done = 0;
  try {
    for (const selected of files) {
      message(`Sending ${done + 1} of ${files.length} to your TV…`);
      const bitmap = await open(selected);
      try {
        const region = cropRect(bitmap.width, bitmap.height, 1, 0.5, 0.5);
        const controller = new AbortController();
        const timeout = setTimeout(() => controller.abort(), 60000);
        try {
          await send(await encode(bitmap, region), controller.signal);
        } finally {
          clearTimeout(timeout);
        }
      } finally {
        bitmap.close();
      }
      done += 1;
    }
    message('');
    succeeded(destination, done);
  } catch (error) {
    message(
      `${done} of ${files.length} uploaded. ` +
        (error.name === 'AbortError'
          ? 'The TV did not respond in time.'
          : error instanceof TypeError
            ? 'The connection was lost. Keep the TV dialog open.'
            : error.message),
      true,
    );
  } finally {
    busy = false;
    file.disabled = false;
    file.value = '';
  }
}

file.addEventListener('change', async () => {
  if (busy) return;
  if (file.files.length > 1) {
    uploadMany([...file.files]);
    return;
  }
  const selected = file.files[0];
  if (!selected) return;
  const generation = ++loading;
  message('Opening your image…');
  try {
    const next = await open(selected);
    if (generation !== loading) {
      next.close();
      return;
    }
    image?.close();
    image = next;
    element('picker-title').textContent = selected.name;
    zoom.value = '1';
    horizontal = vertical = 0.5;
    picker.hidden = true;
    editor.hidden = false;
    draw();
    message('');
    zoom.focus();
  } catch (error) {
    if (generation === loading) message(error.message || 'This image could not be opened.', true);
  }
  file.value = '';
});

zoom.addEventListener('input', () => {
  if (!busy) draw();
});
element('change').addEventListener('click', () => file.click());
element('another').addEventListener('click', () => {
  image?.close();
  image = undefined;
  file.value = '';
  file.disabled = false;
  editor.reset();
  editor.hidden = true;
  element('success').hidden = true;
  element('storage-footer').hidden = false;
  picker.hidden = false;
  element('picker-title').textContent = 'Choose one or more images';
  zoom.value = '1';
  horizontal = vertical = 0.5;
  drag = undefined;
  message('');
  picker.focus();
});
canvas.addEventListener('pointerdown', (event) => {
  if (!image || busy) return;
  canvas.setPointerCapture(event.pointerId);
  drag = { x: event.clientX, y: event.clientY };
});
canvas.addEventListener('pointermove', (event) => {
  if (!drag || busy) return;
  const rect = canvas.getBoundingClientRect();
  const current = crop();
  horizontal = panPosition(horizontal, event.clientX - drag.x, image.width, current.w, rect.width);
  vertical = panPosition(vertical, event.clientY - drag.y, image.height, current.h, rect.height);
  drag = { x: event.clientX, y: event.clientY };
  draw();
});
for (const event of ['pointerup', 'pointercancel', 'lostpointercapture'])
  canvas.addEventListener(event, () => {
    drag = undefined;
  });

editor.addEventListener('submit', async (event) => {
  event.preventDefault();
  if (busy || !image) return;
  const destination = await storageReady;
  if (!destination) {
    message('Could not read the TV storage path. Close and reopen this dialog.', true);
    return;
  }
  busy = true;
  for (const input of editor.querySelectorAll('input, button')) input.disabled = true;
  file.disabled = true;
  message('Preparing your background…');
  const controller = new AbortController();
  const timeout = setTimeout(() => controller.abort(), 45000);
  try {
    const blob = await encode(image, crop());
    message('Sending to your TV…');
    await send(blob, controller.signal);
    succeeded(destination, 1);
    message('');
  } catch (error) {
    message(
      error.name === 'AbortError'
        ? 'The TV did not respond in time. Check the TV gallery before retrying.'
        : error instanceof TypeError
          ? 'The connection was lost. Keep the TV dialog open and check the gallery before retrying.'
          : error.message,
      true,
    );
  } finally {
    clearTimeout(timeout);
    busy = false;
    for (const input of editor.querySelectorAll('input, button')) input.disabled = false;
    file.disabled = false;
  }
});
