// Fork: copy the packaged IPK and Homebrew feed from dist/ into repo/, which is committed
// and served from raw.githubusercontent.com. Older IPKs are removed to keep the repo small.
import fs from 'node:fs/promises';
import path from 'node:path';

const root = path.resolve(import.meta.dirname, '..');
const dist = path.join(root, 'dist');
const repo = path.join(root, 'repo');
const manifest = JSON.parse(await fs.readFile(path.join(root, 'appinfo.json'), 'utf8'));
await fs.rm(repo, { recursive: true, force: true });
await fs.mkdir(repo, { recursive: true });
const files = [
  `${manifest.id}_${manifest.version}_arm.ipk`,
  'repo.json',
  `${manifest.id}.manifest.json`,
  manifest.largeIcon,
  'description.html',
];
for (const file of files) await fs.copyFile(path.join(dist, file), path.join(repo, file));
console.log(`repo/ ready for ${manifest.id} ${manifest.version}`);
