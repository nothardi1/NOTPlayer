// Edits data/sites.json in the project's repository. There is no server of our
// own: the page talks to GitHub with the owner's key, and only that key can save.
'use strict';

const REPO = 'nothardi1/NOTPlayer';
const FILE = 'data/sites.json';
/** Fingerprints of the keys that may make accounts on the server. */
const ADMINS = 'data/admins.json';
const API = `https://api.github.com/repos/${REPO}/`;
const NEW_KEY = 'https://github.com/settings/personal-access-tokens/new?' + new URLSearchParams({
  name: 'NOTPlayer admin', description: 'Edits the list of sites in NOTPlayer', target_name: 'nothardi1', expires_in: '90', contents: 'write',
});
/** Opens Cloudflare's own setup with the folder `server` of this project. */
const NEW_SERVER = 'https://deploy.workers.cloudflare.com/?url=' + encodeURIComponent(`https://github.com/${REPO}/tree/main/server`);
const GOOGLE_KEY = 'https://aistudio.google.com/apikey';
const LIMIT = { title: 60, about: 160, part: 40, parts: 12 };

const root = document.getElementById('app');
let key = '';
function toText(l) { return JSON.stringify(l, null, 2) + '\n'; }
let list = { sections: [] };
/** What is on GitHub: the text to compare with, and the version it belongs to. */
let online = { text: toText(list), sha: '' };
let added = new Set();
let busy = false;

// ---------------------------------------------------------------- small helpers
function h(tag, props = {}, ...children) {
  const el = document.createElement(tag);
  for (const [k, v] of Object.entries(props)) {
    if (k.startsWith('on')) el.addEventListener(k.slice(2), v);
    else if (k in el && k !== 'list') el[k] = v;
    else if (v !== undefined && v !== false) el.setAttribute(k, v === true ? '' : v);
  }
  el.append(...children.flat().filter((c) => c !== null && c !== undefined && c !== false));
  return el;
}
const button = (text, onclick, className = 'btn') => h('button', { type: 'button', className, onclick }, text);
const field = (label, props) => { const input = h('input', { className: 'field', autocomplete: 'off', ...props }); return { input, row: h('label', {}, label, input) }; };
const store = {
  get() { try { return sessionStorage.getItem('key') || localStorage.getItem('key') || ''; } catch { return ''; } },
  set(value, keep) { try { (keep ? localStorage : sessionStorage).setItem('key', value); } catch {} },
  clear() { try { sessionStorage.removeItem('key'); localStorage.removeItem('key'); } catch {} },
};
const dirty = () => toText(list) !== online.text;

let toastTimer;
function say(text, bad = false) {
  document.querySelector('.toast')?.remove();
  document.body.append(h('div', { className: 'toast' + (bad ? ' bad' : ''), role: bad ? 'alert' : 'status' }, text));
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => document.querySelector('.toast')?.remove(), bad ? 9000 : 5000);
}

/** Accepts "example.com" as well as a full address. Returns '' if it cannot be a website. */
function address(typed) {
  const t = typed.trim();
  if (!t || /\s/.test(t)) return '';
  try {
    const u = new URL(/^[a-z][a-z0-9+.-]*:/i.test(t) && !/^[^/]+:\d+/.test(t) ? t : 'https://' + t);
    return /^https?:$/.test(u.protocol) && u.hostname.includes('.') ? u.href : '';
  } catch { return ''; }
}
const hostOf = (url) => { try { return new URL(url).hostname.replace(/^www\./, ''); } catch { return url; } };
const nameFrom = (url) => { const n = hostOf(url).split('.').at(-2) ?? hostOf(url); return n[0].toUpperCase() + n.slice(1); };

function icon(site) {
  const el = h('span', { className: 'icon', 'aria-hidden': 'true' }, [...site.title][0] ?? '?');
  const img = h('img', { alt: '', referrerPolicy: 'no-referrer' });
  // Google answers with a tiny globe when it knows no icon; the letter is better then.
  img.onload = () => { if (img.naturalWidth > 16) { el.replaceChildren(img); el.classList.add('loaded'); } };
  img.src = `https://www.google.com/s2/favicons?domain=${encodeURIComponent(hostOf(site.url))}&sz=64`;
  return el;
}

// ----------------------------------------------------------------------- GitHub
const WHY = {
  401: 'ئەم کلیلە هەڵەیە یان کاتی بەسەرچووە. کلیلێکی نوێ دروست بکە.',
  403: 'ئەم کلیلە مۆڵەتی نووسینی نییە. دڵنیابە کە NOTPlayer هەڵبژێردراوە و Contents لەسەر «Read and write»ـە.',
  404: 'ئەم کلیلە پڕۆژەی NOTPlayer نابینێت. لە کاتی دروستکردندا هەڵیبژێرە.',
};
class Trouble extends Error { constructor(status, text) { super(text); this.status = status; } }

async function github(path, options = {}) {
  let res;
  try {
    res = await fetch(API + path, {
      ...options, cache: 'no-store', referrerPolicy: 'no-referrer',
      headers: { accept: 'application/vnd.github+json', authorization: 'Bearer ' + key, 'content-type': 'application/json' },
    });
  } catch { throw new Trouble(0, 'پەیوەندی بە GitHub نەکرا. هێڵی ئینتەرنێتەکەت بپشکنە.'); }
  if (!res.ok) throw new Trouble(res.status, WHY[res.status] ?? `GitHub وەڵامی نەدایەوە (${res.status}). دوای کەمێک هەوڵ بدەوە.`);
  return res.json();
}
const encode = (text) => btoa(Array.from(new TextEncoder().encode(text), (b) => String.fromCharCode(b)).join(''));
const decode = (b64) => new TextDecoder().decode(Uint8Array.from(atob(b64.replace(/\s/g, '')), (c) => c.charCodeAt(0)));

async function download() {
  const file = await github(`contents/${FILE}?ref=main`);
  const data = JSON.parse(decode(file.content));
  return { data, text: toText(data), sha: file.sha };
}
function use(latest) {
  list = latest.data;
  online = { text: latest.text, sha: latest.sha };
  added = new Set();
}

async function signIn(value, keep) {
  key = value;
  // The project is public, so reading proves nothing. Storing an unused scrap of
  // text needs the right to write, and changes nothing anyone can see.
  try {
    await github('git/blobs', { method: 'POST', body: JSON.stringify({ content: 'NOTPlayer', encoding: 'utf-8' }) });
    use(await download());
  } catch (e) { key = ''; throw e; }
  if (keep !== undefined) { store.clear(); store.set(value, keep); }
  editor();
}
async function signOut() {
  if (dirty() && !(await ask('گۆڕانکارییە پاشەکەوت نەکراوەکان لەدەست دەچن.', 'چوونە دەرەوە', 'مانەوە'))) return;
  store.clear();
  key = fresh = '';
  everyone = null;
  list = { sections: [] };
  online = { text: toText(list), sha: '' };
  enter();
}

/** One line for the history on GitHub. */
function summary() {
  const urls = (l) => new Map(l.sections.flatMap((s) => s.sites.map((x) => [x.url, x.title])));
  const [before, now] = [urls(JSON.parse(online.text)), urls(list)];
  const plus = [...now].filter(([u]) => !before.has(u)).map(([, t]) => t);
  const minus = [...before].filter(([u]) => !now.has(u)).map(([, t]) => t);
  const server = JSON.parse(online.text).translator !== list.translator && (list.translator ? 'translate for everyone' : 'no shared translation');
  const parts = [plus.length && 'add ' + plus.join(', '), minus.length && 'remove ' + minus.join(', '), server].filter(Boolean);
  return ('Sites: ' + (parts.join('; ') || 'edit')).slice(0, 200);
}

async function save() {
  if (busy || !dirty()) return;
  busy = true;
  status();
  const text = toText(list);
  try {
    const done = await github('contents/' + FILE, {
      method: 'PUT', body: JSON.stringify({ message: summary(), content: encode(text), sha: online.sha, branch: 'main' }),
    });
    online = { text, sha: done.content.sha };
    added = new Set();
    say('پاشەکەوت کرا. لە ماوەی 5 خولەکدا لە ئەپەکەدا دەردەکەوێت.');
  } catch (e) {
    if (e.status === 409 || e.status === 422) await conflict();
    else say(e.message, true);
  }
  busy = false;
  editor();
}

/** The list was changed somewhere else since it was opened here. */
async function conflict() {
  try {
    const latest = await download();
    if (await ask('لیستەکە لە شوێنێکی تر گۆڕدراوە. ئەگەر وەشانە نوێیەکە بهێنیت، گۆڕانکارییەکانی ئێرە لەدەست دەچن.', 'هێنانی وەشانە نوێیەکە', 'هێشتنەوەی هی ئێرە')) use(latest);
    else online = { text: latest.text, sha: latest.sha };
  } catch (e) { say(e.message, true); }
}

// ------------------------------------------------------------------ signing in
function enter(message = '') {
  const input = h('input', { className: 'field', type: 'password', name: 'password', autocomplete: 'current-password', dir: 'ltr', required: true, placeholder: 'github_pat_…', 'aria-label': 'کلیلی GitHub' });
  const keep = h('input', { type: 'checkbox' });
  const problem = h('p', { className: 'problem', role: 'alert' }, message);
  const go = h('button', { className: 'btn main' }, 'چوونە ژوورەوە');
  const submit = async (e) => {
    e.preventDefault();
    go.disabled = true;
    problem.textContent = '';
    try { await signIn(input.value.trim(), keep.checked); } catch (err) { problem.textContent = err.message; go.disabled = false; }
  };
  root.replaceChildren(h('div', { className: 'enter' },
    h('header', {}, h('img', { src: 'icon.svg', alt: '' }), h('div', {}, h('h1', {}, 'بەڕێوەبردنی NOTPlayer'), h('p', { className: 'hint' }, 'ماڵپەڕەکانی ناو ئەپەکە لێرەوە زیاد بکە و ڕێکیان بخە.'))),
    h('ol', { className: 'steps' },
      h('li', {}, h('b', {}, 'کلیلێک لە GitHub دروست بکە'),
        h('ul', { className: 'hint' },
          h('li', {}, 'لە بەشی ', h('bdi', {}, 'Repository access'), '، ', h('bdi', {}, 'Only select repositories'), ' هەڵبژێرە، پاشان NOTPlayer.'),
          h('li', {}, 'لە خوارەوە Generate token دابگرە و کلیلەکە کۆپی بکە.')),
        h('a', { className: 'btn', href: NEW_KEY, target: '_blank', rel: 'noopener noreferrer' }, 'کردنەوەی GitHub')),
      h('li', {}, h('b', {}, 'کلیلەکە لێرە دابنێ'),
        h('form', { onsubmit: submit },
          h('input', { type: 'text', name: 'username', autocomplete: 'username', value: 'nothardi1', hidden: true }),
          input, h('label', { className: 'tick' }, keep, 'لەم ئامێرەدا بمهێڵەوە'), problem, go),
        h('p', { className: 'hint' }, 'ئەم کلیلە وەک وشەی نهێنییە: هەر کەسێک هەیبێت دەتوانێت پڕۆژەکەت بگۆڕێت. مەیدە بە کەس.')))));
}

// ---------------------------------------------------------------------- editor
const move = (items, from, to) => { if (to >= 0 && to < items.length) items.splice(to, 0, ...items.splice(from, 1)); };

function status() {
  const el = document.querySelector('.top .state');
  if (!el) return;
  const changed = dirty();
  el.classList.toggle('dirty', changed);
  el.lastChild.textContent = busy ? 'پاشەکەوت دەکرێت…' : changed ? 'گۆڕانکاری پاشەکەوت نەکراوت هەیە' : 'هەموو شتێک پاشەکەوتە';
  document.getElementById('save').disabled = busy || !changed;
  document.getElementById('undo').hidden = busy || !changed;
}

function editor() {
  const top = h('header', { className: 'top' },
    h('img', { src: 'icon.svg', alt: '' }),
    h('div', { className: 'state', role: 'status' }, h('b', {}, 'ماڵپەڕەکانی NOTPlayer'), h('span', {})),
    h('button', { type: 'button', className: 'btn main', id: 'save', onclick: save }, 'پاشەکەوتکردن'),
    h('button', { type: 'button', className: 'btn', id: 'undo', onclick: () => { list = JSON.parse(online.text); added = new Set(); editor(); } }, 'هەڵوەشاندنەوە'),
    button('چوونە دەرەوە', signOut));
  root.replaceChildren(top, h('main', {}, quick(), translator(), accounts(), android(), list.sections.map(section),
    h('div', {}, button('+ بەشێکی نوێ', () => rename({ title: '', sites: [] }, true)))));
  status();
}

/** Where the app gets its translations. Set up once, for everyone. */
function translator() {
  const link = (text, href) => h('a', { className: 'btn', href, target: '_blank', rel: 'noopener noreferrer' }, text);
  if (list.translator) {
    const result = h('p', { className: 'hint', role: 'status' });
    const test = button('تاقیکردنەوە', async () => {
      test.disabled = true;
      result.className = 'hint';
      result.textContent = 'چاوەڕێ بکە…';
      const answer = await sample(list.translator);
      result.className = answer.ok ? 'fine' : 'problem';
      result.textContent = answer.ok ? `کار دەکات: «${SAMPLE}» ← «${answer.text}»` : answer.text;
      test.disabled = false;
    });
    return h('section', { className: 'quick' },
      h('h2', {}, 'وەرگێڕانی خۆکار بۆ هەمووان'),
      h('p', { className: 'hint' }, 'چالاکە. بەکارهێنەران پێویستیان بە هیچ کلیلێک نییە.'),
      h('p', { className: 'server' }, list.translator.replace(/^https:\/\//, '')), result,
      h('div', { className: 'line' }, test, button('لابردن', async () => {
        if (!(await ask('ئەگەر لایببەیت، هەر بەکارهێنەرێک دووبارە کلیلی خۆی پێویست دەبێت.', 'لابردن', 'هێشتنەوە'))) return;
        delete list.translator;
        editor();
      }, 'btn bad')));
  }
  const url = field('ناونیشانی سێرڤەرەکە', { dir: 'ltr', placeholder: 'yoursite.com/translate.php', inputMode: 'url', autocapitalize: 'none', spellcheck: false });
  const problem = h('p', { className: 'problem', role: 'alert' });
  const go = h('button', { className: 'btn main' }, 'تاقیکردنەوە و چالاککردن');
  return h('section', { className: 'quick', id: 'translator' },
    h('h2', {}, 'وەرگێڕانی خۆکار بۆ هەمووان'),
    h('p', { className: 'hint' }, 'یەک جار ئەمە بکە، ئیتر هیچ بەکارهێنەرێک پێویستی بە کلیل نابێت.'),
    h('ol', { className: 'todo' },
      h('li', {}, h('span', {}, 'کلیلێکی Gemini دروست بکە و کۆپی بکە.'), link('کردنەوەی Google', GOOGLE_KEY)),
      h('li', {}, h('span', {}, 'ئەم فایلە دابەزێنە و لە Hostinger (یان هەر هۆستێکی PHP) بیخەرە ناو فۆڵدەری ', h('bdi', {}, 'public_html'), '.'),
        h('a', { className: 'btn', href: 'translate.php', download: 'translate.php' }, 'دابەزاندنی فایل')),
      h('li', {}, h('span', {}, 'ناونیشانی فایلەکە لە وێبگەڕ بکەرەوە، وەک ', h('bdi', {}, 'yoursite.com/translate.php'), '. کلیلەکە لەوێ دابنێ.')),
      h('li', {}, h('span', {}, 'هەمان ناونیشان لێرە دابنێ.'))),
    h('form', { className: 'row two', async onsubmit(e) {
      e.preventDefault();
      problem.textContent = '';
      const u = address(url.input.value);
      if (!u) { problem.textContent = 'ناونیشانەکە دروست نییە. وەک yoursite.com/translate.php بینووسە.'; return; }
      const at = u.replace(/[?#].*$/, '').replace(/^http:/, 'https:').replace(/\/+$/, '');
      go.disabled = true;
      const answer = await sample(at);
      go.disabled = false;
      if (!answer.ok) { problem.textContent = answer.text; return; }
      list.translator = at;
      editor();
      say(`کار دەکات: «${answer.text}». ئێستا «پاشەکەوتکردن» دابگرە.`);
    } }, url.row, go), problem,
    h('p', { className: 'hint' }, 'هۆستت نییە؟ دەتوانیت سێرڤەرەکە بەخۆڕایی ', h('a', { href: NEW_SERVER, target: '_blank', rel: 'noopener noreferrer' }, 'لە Cloudflare'), ' دروست بکەیت.'));
}

// -------------------------------------------------------------------- accounts
let everyone = null;
const hex = (buffer) => [...new Uint8Array(buffer)].map((b) => b.toString(16).padStart(2, '0')).join('');
const sha256 = async (text) => hex(await crypto.subtle.digest('SHA-256', new TextEncoder().encode(text)));
const pause = (ms) => new Promise((r) => setTimeout(r, ms));

/** The server must never see the GitHub key itself, only something made from it that cannot be turned back. */
const pass = () => sha256('NOTPlayer accounts\n' + key);

async function people(action = 'list', name = '', password = '') {
  let res, body;
  try {
    res = await fetch(JSON.parse(online.text).translator + '/people', { method: 'POST', cache: 'no-store', referrerPolicy: 'no-referrer', body: JSON.stringify({ admin: await pass(), action, name, password }) });
    body = await res.json();
  } catch { throw new Trouble(404, 'سێرڤەرەکە هێشتا هەژماری تێدا نییە. فایلی translate.php نوێ بکەرەوە: لە خوارەوە دایبەزێنە و لە Hostinger لە جێی کۆنەکە دایبنێ.'); }
  if (res.ok) { everyone = body.people; return; }
  const why = { 409: 'ئەم ناوە پێشتر هەیە. ناوێکی تر هەڵبژێرە.', 422: body.error?.message === 'password' ? 'وشەی نهێنی دەبێت لانیکەم 6 پیت بێت.' : 'لە ناوەکەدا تەنها پیت، ژمارە، بۆشایی، خاڵ و هێڵ بەکار بهێنە.' };
  throw new Trouble(res.status, why[res.status] ?? `سێرڤەرەکە وەڵامێکی نەگونجاوی دایەوە (${res.status}).`);
}
/** Puts this key's fingerprint into the project. That proves to the server that the owner is asking. */
async function register() {
  const mine = await sha256(await pass());
  let old = null;
  try { old = await github(`contents/${ADMINS}?ref=main`); } catch (e) { if (e.status !== 404) throw e; }
  const keys = old ? JSON.parse(decode(old.content)).keys ?? [] : [];
  if (!keys.includes(mine)) {
    await github('contents/' + ADMINS, { method: 'PUT', body: JSON.stringify({
      message: 'Admin page: let this key make accounts', content: encode(JSON.stringify({ keys: [mine, ...keys].slice(0, 3) }, null, 2) + '\n'), sha: old?.sha, branch: 'main' }) });
  }
}

function accounts() {
  if (!JSON.parse(online.text).translator) return null;
  const rows = h('div', { className: 'people' });
  const problem = h('p', { className: 'problem', role: 'alert' });
  const state = h('p', { className: 'hint', role: 'status' });
  const box = h('section', { className: 'quick', id: 'accounts' }, h('h2', {}, 'هەژماری بەکارهێنەران'),
    h('p', { className: 'hint' }, 'ناو و وشەی نهێنی بۆ هەر کەسێک دروست بکە. کە لە ئەپەکە پێی چووە ژوورەوە، لیستی «سەیرکراو» و «دواتر»ـی لە هەموو ئامێرەکانی دەبێت.'));
  const run = async (...what) => {
    problem.textContent = '';
    try { await people(...what); show(); return true; } catch (e) { problem.textContent = e.message; return false; }
  };
  const day = (t) => (t ? new Date(t * 1000).toLocaleDateString('en-GB') : 'هێشتا نا');
  const show = () => {
    state.textContent = everyone.length ? '' : 'هێشتا هیچ هەژمارێک نییە.';
    rows.replaceChildren(...everyone.map((p) => h('button', { type: 'button', className: 'person', onclick: () => person(p, run) },
      h('b', { dir: 'auto' }, p.name), h('small', {}, `${p.films} فیلم و زنجیرە`), h('small', {}, 'دوا چوونەژوورەوە: ', h('bdi', {}, day(p.seen))))));
  };
  const name = field('ناو', { maxLength: 32, dir: 'auto', autocapitalize: 'none', spellcheck: false, required: true });
  const password = field('وشەی نهێنی', { value: invent(), maxLength: 60, dir: 'ltr', spellcheck: false, required: true });
  const go = h('button', { className: 'btn main' }, 'دروستکردنی هەژمار');
  const form = h('form', { className: 'row three', hidden: true, async onsubmit(e) {
    e.preventDefault();
    go.disabled = true;
    const [n, p] = [name.input.value.trim(), password.input.value];
    if (await run('add', n, p)) { name.input.value = ''; password.input.value = invent(); hand(n, p); }
    go.disabled = false;
  } }, name.row, password.row, go);
  const begin = async () => {
    state.textContent = 'چاوەڕێ بکە…';
    for (let i = 0; ; i++) {
      try { await people(); break; } catch (e) {
        if (e.status !== 403 || i > 40) { state.textContent = ''; problem.textContent = e.message; box.append(h('div', {}, h('a', { className: 'btn', href: 'translate.php', download: 'translate.php' }, 'دابەزاندنی فایل'))); return; }
        if (!box.isConnected) return;
        try { if (i === 0) await register(); } catch (f) { state.textContent = ''; problem.textContent = f.message; return; }
        if (i === 1) state.textContent = 'یەکەم جارە بەم کلیلە. ڕەنگە چەند خولەکێک بخایەنێت. پەڕەکە دامەخە…';
        await pause(i < 2 ? 5000 : 10000);
      }
    }
    form.hidden = false;
    show();
  };
  box.append(form, problem, state, rows);
  if (everyone) { form.hidden = false; show(); } else begin();
  return box;
}
/** Easy to read out and to type on a phone. Without letters that look alike. */
function invent() {
  const from = 'abcdefghjkmnpqrstuvwxyz23456789';
  const at = [...crypto.getRandomValues(new Uint32Array(9))].map((n) => from[n % from.length]).join('');
  return `${at.slice(0, 3)}-${at.slice(3, 6)}-${at.slice(6)}`;
}
/** The password is shown this once; the server only keeps something made from it. */
function hand(name, password) {
  const text = `NOTPlayer\nناو: ${name}\nوشەی نهێنی: ${password}`;
  const copy = button('کۆپیکردن', async () => { try { await navigator.clipboard.writeText(text); copy.textContent = 'کۆپی کرا'; } catch { getSelection().selectAllChildren(card); } }, 'btn main');
  const card = h('p', { className: 'server' }, h('bdi', {}, name), h('br'), h('bdi', {}, password));
  const d = h('dialog', { onclose: () => d.remove() }, h('form', { method: 'dialog' }, h('h2', {}, 'هەژمارەکە ئامادەیە'),
    h('p', { className: 'hint' }, 'ئەمە بنێرە بۆ کەسەکە. وشەی نهێنی دووبارە پیشان نادرێتەوە.'), card, h('div', { className: 'line' }, copy, h('button', { className: 'btn' }, 'تەواو'))));
  document.body.append(d);
  d.showModal();
}
function person(p, run) {
  const password = field('وشەی نهێنیی نوێ', { value: invent(), maxLength: 60, dir: 'ltr', spellcheck: false });
  const d = h('dialog', { onclose: () => d.remove() }, h('form', { async onsubmit(e) {
    e.preventDefault();
    const word = password.input.value;
    if (word.length < 6) { password.input.focus(); return; }
    d.close();
    if (await run('password', p.name, word)) hand(p.name, word);
  } }, h('h2', { dir: 'auto' }, p.name), password.row, h('p', { className: 'hint' }, 'لە هەموو ئامێرەکانی دەچێتە دەرەوە و دەبێت بە وشە نوێیەکە بچێتەوە ژوورەوە.'),
    h('div', { className: 'line' }, h('button', { className: 'btn main' }, 'گۆڕین'), button('پاشگەزبوونەوە', () => d.close()), h('span', { className: 'grow' }),
      button('سڕینەوەی هەژمار', async () => { d.close(); if (await ask(`هەژماری «${p.name}» و لیستەکەی لەسەر سێرڤەر دەسڕێنەوە.`, 'سڕینەوە', 'هێشتنەوە')) run('remove', p.name); }, 'btn bad'))));
  document.body.append(d);
  d.showModal();
}

// --------------------------------------------------------------------- Android
const SECRET = 'ANDROID_KEY';
const NEW_SECRET = `https://github.com/${REPO}/settings/secrets/actions/new`;
/** Whether the newest version can be installed on phones. Only versions signed with the permanent key can. */
let phones = null;
/** Stays on the page until it is closed, also when something else is edited meanwhile. */
let fresh = '';

/** Android only replaces an app by one signed with the same key. It is made here once. */
function android() {
  const inside = h('div', { className: 'phones' });
  const made = { get() { try { return localStorage.getItem('android-key') || ''; } catch { return ''; } }, set() { try { localStorage.setItem('android-key', new Date().toLocaleDateString('en-GB')); } catch {} } };
  const hint = (text) => h('p', { className: 'hint' }, text);
  const show = () => {
    if (phones) { inside.replaceChildren(h('p', { className: 'fine' }, 'چالاکە. مۆبایلەکان لە ناو ئەپەکەدا نوێ دەبنەوە.')); return; }
    if (fresh) { steps(); return; }
    const start = button('دروستکردنی کلیل', async () => {
      if (made.get() && !(await ask('پێشتر کلیلێکت دروست کردووە. ئەگەر لە GitHub داتناوە، پێویستت بە دانەیەکی نوێ نییە.', 'کلیلێکی نوێ', 'پاشگەزبوونەوە'))) return;
      start.disabled = true;
      start.textContent = 'چاوەڕێ بکە…';
      try { fresh = await makeAndroidKey(); made.set(); keep(); show(); } catch { say('کلیلەکە دروست نەکرا. لە وێبگەڕێکی نوێتر هەوڵ بدەوە.', true); show(); }
    }, 'btn main');
    inside.replaceChildren(
      hint('ئەندرۆید تەنها ئەو کاتە ئەپێک نوێ دەکاتەوە کە هەموو وەشانەکانی بە هەمان کلیل واژۆ کرابن. ئەم کلیلە تەنها یەک جار دروست دەکرێت.'),
      h('p', { className: 'hint' }, ...(made.get() ? ['دوا کلیل: ', h('bdi', {}, made.get()), '. کە وەشانی داهاتووت بڵاو کردەوە، ئێرە دەبێت بە «چالاکە».'] : [])), h('div', {}, start));
  };
  const keep = () => h('a', { href: URL.createObjectURL(new Blob([fresh], { type: 'text/plain' })), download: 'NOTPlayer-android-key.txt' }).click();
  const steps = () => {
    const copy = (label, text) => { const b = button(label, async () => { try { await navigator.clipboard.writeText(text); b.textContent = 'کۆپی کرا'; setTimeout(() => (b.textContent = label), 2500); } catch { say('کۆپی نەکرا. لە فایلە دابەزێنراوەکەوە کۆپی بکە.', true); } }, 'btn main'); return b; };
    inside.replaceChildren(h('ol', { className: 'todo' },
      h('li', {}, h('span', {}, 'GitHub بکەرەوە. ئەم پەڕەیەش بە کراوەیی بهێڵەوە.'), h('a', { className: 'btn', href: NEW_SECRET, target: '_blank', rel: 'noopener noreferrer' }, 'کردنەوەی GitHub')),
      h('li', {}, h('span', {}, 'ناوەکە کۆپی بکە و لە خانەی ', h('bdi', {}, 'Name'), ' دایبنێ: ', h('bdi', {}, SECRET)), copy('کۆپیکردنی ناو', SECRET)),
      h('li', {}, h('span', {}, 'کلیلەکە کۆپی بکە و لە خانەی ', h('bdi', {}, 'Secret'), ' دایبنێ.'), copy('کۆپیکردنی کلیل', fresh)),
      h('li', {}, h('span', {}, 'پاشان دوگمەی ', h('bdi', {}, 'Add secret'), ' دابگرە.'))),
    hint('فایلی NOTPlayer-android-key.txt دابەزی. لە شوێنێکی پارێزراو هەڵیبگرە و مەیدە بە کەس. هەر کەسێک هەیبێت دەتوانێت بە ناوی تۆوە ئەپ دروست بکات.'));
  };
  if (phones === null) {
    github('releases/latest').then((r) => { phones = r.assets.some((a) => a.name === 'NOTPlayer.apk'); if (phones) show(); }).catch(() => {});
  }
  show();
  return h('section', { className: 'quick', id: 'android' }, h('h2', {}, 'نوێکردنەوەی ئەندرۆید'), inside);
}

const SAMPLE = 'Where have you been?';
/** Asks the server for one line, the way the app does. */
async function sample(server) {
  try {
    const film = [...crypto.getRandomValues(new Uint8Array(16))].map((b) => b.toString(16).padStart(2, '0')).join('');
    const res = await fetch(server + '/translate', { method: 'POST', cache: 'no-store', referrerPolicy: 'no-referrer', body: JSON.stringify({ film, at: [0], lines: [SAMPLE], context: [] }) });
    const body = await res.text();
    if (!res.ok) {
      let why = '';
      try { why = JSON.parse(body).error.message; } catch {}
      if (res.status === 501) return { ok: false, text: 'سێرڤەرەکە هێشتا کلیلێکی کارای نییە. ناونیشانەکەی لە وێبگەڕ بکەرەوە و کلیلەکە دابنێ. ' + why };
      if (res.status === 429) return { ok: false, text: 'سێرڤەرەکە کار دەکات، بەڵام ئێستا قەرەباڵغە. دوای خولەکێک دووبارە هەوڵ بدەوە.' };
      return { ok: false, text: `سێرڤەرەکە وەڵامێکی نەگونجاوی دایەوە (${res.status}). ${why}` };
    }
    const text = body.split('\n').filter((l) => l.startsWith('data:')).flatMap((l) => JSON.parse(l.slice(5)).candidates?.[0]?.content?.parts ?? []).map((p) => p.text ?? '').join('');
    const line = /\|(.+)/.exec(text)?.[1].trim();
    return line ? { ok: true, text: line } : { ok: false, text: 'سێرڤەرەکە وەڵامی دایەوە، بەڵام وەرگێڕانی تێدا نەبوو.' };
  } catch {
    return { ok: false, text: 'سێرڤەرەکە نەدۆزرایەوە. ناونیشانەکە بپشکنە. ئەگەر تازە دروستت کردووە، خولەکێک چاوەڕێ بکە.' };
  }
}

/** The most common job, always on top: address, name, section, done. */
function quick() {
  const url = field('ناونیشانی ماڵپەڕ', { dir: 'ltr', placeholder: 'example.com', inputMode: 'url', autocapitalize: 'none', spellcheck: false });
  const name = field('ناو', { maxLength: LIMIT.title, dir: 'auto' });
  const where = sectionPicker(0);
  const problem = h('p', { className: 'problem', role: 'alert' });
  url.input.addEventListener('blur', () => { const u = address(url.input.value); if (u && !name.input.value) name.input.value = nameFrom(u); });
  return h('form', { className: 'quick', onsubmit(e) {
    e.preventDefault();
    const u = address(url.input.value);
    if (!u) { problem.textContent = 'ناونیشانەکە دروست نییە. وەک example.com بینووسە.'; url.input.focus(); return; }
    const twin = list.sections.flatMap((s) => s.sites).find((s) => s.url === u);
    if (twin) { problem.textContent = `ئەم ناونیشانە پێشتر هەیە، بە ناوی «${twin.title}».`; return; }
    if (!list.sections.length) list.sections.push({ title: 'فیلم و زنجیرە', sites: [] });
    list.sections[Number(where.input.value) || 0].sites.push({ title: name.input.value.trim() || nameFrom(u), url: u });
    added.add(u);
    editor();
    say('زیادکرا. کە تەواو بوویت، «پاشەکەوتکردن» دابگرە.');
    document.querySelector('.quick input').focus({ preventScroll: true });
  } },
  h('h2', {}, 'زیادکردنی ماڵپەڕ'),
  h('div', { className: 'row' }, url.row, name.row, where.row, h('button', { className: 'btn main' }, 'زیادکردن')), problem);
}
function sectionPicker(selected) {
  const input = h('select', { className: 'field' }, list.sections.map((s, i) => h('option', { value: i, selected: i === selected }, s.title)));
  return { input, row: h('label', {}, 'بەش', input) };
}

function section(s, at) {
  const shift = (to) => { move(list.sections, at, to); editor(); };
  return h('section', { className: 'section' },
    h('header', {}, h('h2', {}, s.title),
      h('button', { type: 'button', className: 'btn small', disabled: at === 0, onclick: () => shift(at - 1), 'aria-label': 'بردنە سەرەوەی ' + s.title }, '↑'),
      h('button', { type: 'button', className: 'btn small', disabled: at === list.sections.length - 1, onclick: () => shift(at + 1), 'aria-label': 'بردنە خوارەوەی ' + s.title }, '↓'),
      button('دەستکاری', () => rename(s), 'btn small')),
    s.sites.length ? h('div', { className: 'tiles' }, s.sites.map((x) => tile(s, x))) : h('p', { className: 'none' }, 'ئەم بەشە بەتاڵە و لە ئەپەکەدا دەرناکەوێت. لە سەرەوە ماڵپەڕێکی بۆ زیاد بکە.'));
}
function tile(s, x) {
  const wide = x.about || x.parts?.length;
  return h('button', { type: 'button', className: 'tile' + (wide ? ' wide' : '') + (added.has(x.url) ? ' new' : ''), onclick: () => edit(s, x) },
    h('span', { className: 'who' }, icon(x), h('span', {}, h('b', { dir: 'auto' }, x.title), x.about ? h('small', { dir: 'auto' }, x.about) : null)),
    x.parts?.length ? h('span', { className: 'parts' }, x.parts.map((p) => h('span', {}, p.title))) : null,
    h('small', { className: 'host' }, hostOf(x.url)));
}

// --------------------------------------------------------------------- dialogs
function dialog(title, body, submit) {
  const problem = h('p', { className: 'problem', role: 'alert' });
  const d = h('dialog', { onclose: () => d.remove() },
    h('form', { oninput: () => { problem.textContent = ''; }, onsubmit(e) { e.preventDefault(); const p = submit(); if (p) problem.textContent = p; else { d.close(); editor(); } } },
      h('h2', {}, title), body, problem,
      h('div', { className: 'line' }, h('button', { className: 'btn main' }, 'باشە'), button('پاشگەزبوونەوە', () => d.close()))));
  document.body.append(d);
  d.showModal();
  return d;
}

/** Resolves to true only for the first answer. */
function ask(text, yes, no) {
  return new Promise((answer) => {
    const d = h('dialog', { onclose: () => { d.remove(); answer(d.returnValue === 'yes'); } },
      h('form', { method: 'dialog' }, h('p', {}, text), h('div', { className: 'line' },
        h('button', { className: 'btn bad', value: 'yes' }, yes), h('button', { className: 'btn', value: 'no' }, no))));
    document.body.append(d);
    d.showModal();
  });
}

function rename(s, isNew = false) {
  const title = field('ناوی بەش', { value: s.title, maxLength: LIMIT.title, dir: 'auto', required: true });
  const remove = isNew ? null : button('سڕینەوەی بەش', async () => {
    if (s.sites.length && !(await ask(`«${s.title}» و ${s.sites.length} ماڵپەڕی ناوی دەسڕێنەوە.`, 'سڕینەوە', 'هێشتنەوە'))) return;
    list.sections.splice(list.sections.indexOf(s), 1);
    d.close();
    editor();
  }, 'btn bad');
  const d = dialog(isNew ? 'بەشێکی نوێ' : 'دەستکاریی بەش', [title.row, remove && h('div', {}, remove)], () => {
    const t = title.input.value.trim();
    if (!t) return 'ناوێک بنووسە.';
    s.title = t;
    if (isNew) list.sections.push(s);
  });
}

function edit(s, x) {
  const title = field('ناو', { value: x.title, maxLength: LIMIT.title, dir: 'auto', required: true });
  const url = field('ناونیشان', { value: x.url, dir: 'ltr', inputMode: 'url', autocapitalize: 'none', spellcheck: false, required: true });
  const about = field('وەسفێکی کورت (ئارەزوومەندانە)', { value: x.about ?? '', maxLength: LIMIT.about, dir: 'auto' });
  const search = field('ناونیشانی گەڕان، ئەگەر گەڕانی خۆکار کار نەکات. {} لە جێی وشەکان دابنێ', { value: x.search ?? '', dir: 'ltr', placeholder: 'example.com/?s={}', autocapitalize: 'none', spellcheck: false });
  const where = sectionPicker(list.sections.indexOf(s));
  const parts = h('div', { className: 'section' });
  const more = button('+ بەستەرێکی خێرا', () => { part({ title: '', url: '' }); parts.lastChild.querySelector('input').focus(); }, 'btn small');
  const part = (p) => {
    const row = h('div', { className: 'part' },
      h('input', { className: 'field', value: p.title, maxLength: LIMIT.part, placeholder: 'ناو', 'aria-label': 'ناوی بەستەر', dir: 'auto' }),
      h('input', { className: 'field', value: p.url, placeholder: 'example.com/films', 'aria-label': 'ناونیشانی بەستەر', dir: 'ltr', autocapitalize: 'none', spellcheck: false }),
      h('button', { type: 'button', className: 'btn small bad', 'aria-label': 'سڕینەوەی بەستەر', onclick: () => { row.remove(); more.disabled = false; } }, '×'));
    parts.append(row);
    more.disabled = parts.children.length >= LIMIT.parts;
  };
  (x.parts ?? []).forEach(part);
  const shift = (by) => { const i = s.sites.indexOf(x); move(s.sites, i, i + by); editor(); order(); };
  const earlier = button('پێشتر', () => shift(-1), 'btn small');
  const later = button('دواتر', () => shift(1), 'btn small');
  const order = () => { const i = s.sites.indexOf(x); earlier.disabled = i === 0; later.disabled = i === s.sites.length - 1; };
  order();
  const remove = button('سڕینەوە', () => { s.sites.splice(s.sites.indexOf(x), 1); d.close(); editor(); say(`«${x.title}» لابرا. تا پاشەکەوتی نەکەیت، ئەپەکە ناگۆڕێت.`); }, 'btn small bad');
  const d = dialog('دەستکاریی ماڵپەڕ', [title.row, url.row, where.row, about.row, search.row,
    h('fieldset', {}, h('legend', {}, 'بەستەری خێرا بۆ بەشەکانی ماڵپەڕەکە (ئارەزوومەندانە)'), parts, h('div', {}, more)),
    h('div', { className: 'line' }, h('span', { className: 'hint' }, 'شوێن'), earlier, later, h('span', { className: 'grow' }), remove)], () => {
    const u = address(url.input.value);
    if (!title.input.value.trim()) return 'ناوێک بنووسە.';
    if (!u) return 'ناونیشانەکە دروست نییە. وەک example.com بینووسە.';
    const find = search.input.value.trim();
    if (find && (!find.includes('{}') || !address(find))) return 'ناونیشانی گەڕان دەبێت {} ـی تێدا بێت، وەک example.com/?s={}';
    const links = [];
    for (const row of parts.children) {
      const [n, a] = [...row.querySelectorAll('input')].map((i) => i.value.trim());
      if (!n && !a) continue;
      if (!n || !address(a)) return 'هەموو بەستەرێکی خێرا ناو و ناونیشانی دروستی پێویستە.';
      links.push({ title: n, url: address(a) });
    }
    if (u !== x.url && added.delete(x.url)) added.add(u);
    x.title = title.input.value.trim();
    x.url = u;
    delete x.about;
    delete x.search;
    delete x.parts;
    if (about.input.value.trim()) x.about = about.input.value.trim();
    // The app looks for {} as it is, so it must not be coded.
    if (find) x.search = (/^https?:/i.test(find) ? '' : 'https://') + find;
    if (links.length) x.parts = links;
    const to = list.sections[Number(where.input.value)];
    if (to !== s) { s.sites.splice(s.sites.indexOf(x), 1); to.sites.push(x); }
  });
}

// ----------------------------------------------------------------------- start
window.addEventListener('beforeunload', (e) => { if (key && dirty()) e.preventDefault(); });
const known = store.get();
if (known) signIn(known).catch((e) => enter(e.message));
else enter();
