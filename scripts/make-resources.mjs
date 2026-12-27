// Turns uBlock Origin's page fixes and stand-in files into the format the ad
// filter reads. The result keeps uBlock Origin's license, GPL-3.0.
// Use: node scripts/make-resources.mjs <uBlock folder> <output file>
import { readFileSync, writeFileSync } from 'node:fs';
import { extname, join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

const [from, to] = process.argv.slice(2);
const load = (file) => import(pathToFileURL(resolve(from, file)));
const base64 = (x) => Buffer.from(x).toString('base64');
const TYPES = {
  '.js': 'application/javascript', '.gif': 'image/gif', '.png': 'image/png', '.html': 'text/html', '.txt': 'text/plain',
  '.css': 'text/css', '.mp3': 'audio/mp3', '.mp4': 'video/mp4', '.xml': 'text/xml', '.json': 'application/json',
};

const { builtinScriptlets } = await load('src/js/resources/scriptlets.js');
const all = builtinScriptlets.map((s) => ({
  name: s.name,
  aliases: s.aliases ?? [],
  kind: { mime: s.name.endsWith('.fn') ? 'fn/javascript' : 'application/javascript' },
  content: base64(s.fn.toString()),
  dependencies: s.dependencies ?? [],
  permission: s.requiresTrust ? 1 : 0,
}));

const { default: files } = await load('src/js/redirect-resources.js');
for (const [name, { alias = [] }] of files) {
  const mime = TYPES[extname(name)] ?? (name === 'empty' ? 'text/plain' : undefined);
  // Files that need a query string answer for something only an extension can do.
  if (!mime || files.get(name).params) continue;
  all.push({ name, aliases: [alias].flat(), kind: { mime }, content: base64(readFileSync(join(from, 'src/web_accessible_resources', name))) });
}

if (all.length < 150) throw new Error(`Only ${all.length} found: the layout of uBlock Origin has changed`);
writeFileSync(to, '[\n' + all.map((r) => JSON.stringify(r)).join(',\n') + '\n]\n');
console.log(all.length, 'resources');
