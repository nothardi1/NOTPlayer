// Translates subtitles for NOTPlayer. The key for Google stays here, so nobody
// who uses the app needs one. A film is only translated once: its lines are
// remembered, and the next viewer gets them at once.
//
//   GET  /film/<id>   what is remembered of a film: {"lines":[[place, check, text], ...]}
//   POST /translate   {film, at:[place, ...], lines:[...], context:[...]}, answered as it is written
import INSTRUCTIONS from './instructions.txt';

/** Tried in this order. Google counts the free requests of each one separately. */
const MODELS = [
  ['gemini-3.5-flash-lite', 'minimal'], ['gemini-3.1-flash-lite', 'minimal'],
  ['gemini-3.8-flash', 'low'], ['gemini-3.6-flash', 'minimal'],
];
const GOOGLE = 'https://generativelanguage.googleapis.com/v1beta/models/';
const HEADERS = { 'access-control-allow-origin': '*', 'access-control-allow-headers': 'content-type', 'x-content-type-options': 'nosniff' };
const MAX = { body: 60_000, lines: 150, line: 600, context: 6 };

/** Until when a model is left alone. Each of Cloudflare's computers learns this by itself. */
const resting = new Map();

const json = (body, status = 200) => new Response(JSON.stringify(body), { status, headers: { ...HEADERS, 'content-type': 'application/json' } });
const refuse = (status, message) => json({ error: { code: status, message } }, status);

export default {
  async fetch(request, env, ctx) {
    if (request.method === 'OPTIONS') return new Response(null, { headers: { ...HEADERS, 'access-control-max-age': '86400' } });
    const path = new URL(request.url).pathname;
    try {
      if (request.method === 'GET' && path === '/') return json({ app: 'NOTPlayer', key: !!env.GEMINI_KEY, memory: !!env.DB });
      const film = /^\/film\/([0-9a-f]{32})$/.exec(path);
      if (request.method === 'GET' && film) return await remembered(env, film[1]);
      if (request.method === 'POST' && path === '/translate') return await translate(request, env, ctx);
      return refuse(404, 'nothing here');
    } catch (e) {
      console.error(e);
      return refuse(500, 'something went wrong');
    }
  },
};

async function translate(request, env, ctx) {
  if (!env.GEMINI_KEY) return refuse(501, 'GEMINI_KEY is not set on this server');
  const text = await request.text();
  if (text.length > MAX.body) return refuse(413, 'too long');
  const ask = check(text);
  if (!ask) return refuse(422, 'not a subtitle');
  if (!(await allowed(request, env, ctx))) return refuse(429, 'the PerDay limit of this server is reached');

  const user = (ask.context.length ? `Earlier lines:\n${ask.context.map(flat).join('\n')}\n\nTranslate:\n` : '') + ask.lines.map((l, i) => `${i}|${flat(l)}\n`).join('');
  let wait = Infinity;
  let daily = true;
  for (const [model, thinkingLevel] of MODELS) {
    const until = resting.get(model);
    if (until && until.time > Date.now()) {
      wait = Math.min(wait, until.time - Date.now());
      daily &&= until.daily;
      continue;
    }
    const res = await fetch(`${env.GOOGLE ?? GOOGLE}${model}:streamGenerateContent?alt=sse`, {
      method: 'POST',
      headers: { 'content-type': 'application/json', 'x-goog-api-key': env.GEMINI_KEY },
      body: JSON.stringify({
        systemInstruction: { parts: [{ text: INSTRUCTIONS }] },
        contents: [{ role: 'user', parts: [{ text: user }] }],
        generationConfig: { thinkingConfig: { thinkingLevel } },
      }),
    });
    if (res.ok) {
      const [viewer, memory] = res.body.tee();
      ctx.waitUntil(remember(env, ask, memory).catch((e) => console.error('not remembered:', e.message)));
      return new Response(viewer, { headers: { ...HEADERS, 'content-type': 'text/event-stream', 'cache-control': 'no-store' } });
    }
    const why = await res.text();
    if (res.status === 429 || res.status === 404 || res.status >= 500) {
      const all = res.status === 404 || why.includes('PerDay');
      const seconds = all ? 1800 : res.status === 429 ? Math.min(90, Math.ceil(Number(/retry in ([\d.]+)s/.exec(why)?.[1] ?? 20)) + 1) : 8;
      resting.set(model, { time: Date.now() + seconds * 1000, daily: all });
      wait = Math.min(wait, seconds * 1000);
      daily &&= all;
      continue;
    }
    console.error(model, res.status, why.slice(0, 500));
    // Refusing the text is about these lines; anything else is about the key.
    if (res.status === 400 && /blocked|prohibited|safety/i.test(why)) return refuse(400, 'Input blocked');
    return refuse(501, `Google refused this server's key: ${readable(why)}`);
  }
  return daily ? refuse(429, 'the PerDay limit of the key is reached') : refuse(429, `Please retry in ${Math.ceil(wait / 1000)}s.`);
}

const flat = (line) => line.replace(/\r?\n/g, '<br>');
const readable = (body) => { try { return JSON.parse(body).error.message.slice(0, 200); } catch { return 'no reason given'; } };

/** Only takes what the app sends, so that this is of no use for anything else. */
function check(text) {
  let a;
  try { a = JSON.parse(text); } catch { return null; }
  const texts = (list, most) => Array.isArray(list) && list.length <= most && list.every((l) => typeof l === 'string' && l.length <= MAX.line);
  const fine = a && /^[0-9a-f]{32}$/.test(a.film) && texts(a.lines, MAX.lines) && a.lines.length > 0 && texts(a.context, MAX.context)
    && Array.isArray(a.at) && a.at.length === a.lines.length && a.at.every((n) => Number.isInteger(n) && n >= 0 && n < 100_000);
  return fine ? a : null;
}

// ---------------------------------------------------------------------- memory
let ready;
function database(env) {
  if (!env.DB) return null;
  ready ??= env.DB.batch([
    env.DB.prepare('CREATE TABLE IF NOT EXISTS parts (film TEXT, at INTEGER, day INTEGER, lines TEXT, PRIMARY KEY (film, at)) WITHOUT ROWID'),
    env.DB.prepare('CREATE TABLE IF NOT EXISTS uses (day INTEGER, who TEXT, n INTEGER, PRIMARY KEY (day, who)) WITHOUT ROWID'),
  ]).catch((e) => { ready = undefined; throw e; });
  return ready.then(() => env.DB);
}
const today = () => Math.floor(Date.now() / 86_400_000);

async function remembered(env, film) {
  let rows = [];
  try {
    const db = await database(env);
    if (db) rows = (await db.prepare('SELECT lines FROM parts WHERE film = ?').bind(film).all()).results;
  } catch (e) { console.error('memory:', e.message); }
  // The rows are JSON already; joining them is much cheaper than reading them.
  const lines = rows.map((r) => r.lines.slice(1, -1)).filter(Boolean).join(',');
  return new Response(`{"lines":[${lines}]}`, { headers: { ...HEADERS, 'content-type': 'application/json', 'cache-control': 'no-store' } });
}

async function remember(env, ask, stream) {
  const answer = await new Response(stream).text();
  let text = '';
  for (const line of answer.split('\n')) {
    if (!line.startsWith('data:')) continue;
    try {
      for (const p of JSON.parse(line.slice(5)).candidates?.[0]?.content?.parts ?? []) if (!p.thought) text += p.text ?? '';
    } catch {}
  }
  const db = await database(env);
  const got = new Map();
  for (const line of text.split('\n')) {
    const m = /^\D*?(\d+)\s*\|(.*)$/.exec(line.trim());
    const t = m?.[2].replace(/<br ?\/?>/g, '\n').trim();
    if (t && ask.lines[m[1]] !== undefined) got.set(ask.at[m[1]], [ask.at[m[1]], mark(ask.lines[m[1]]), t]);
  }
  if (!db || !got.size) return;
  // Viewers start at different places, so parts overlap. The longer one is kept.
  await db.prepare('INSERT INTO parts (film, at, day, lines) VALUES (?, ?, ?, ?) ON CONFLICT (film, at) DO UPDATE SET lines = excluded.lines, day = excluded.day WHERE length(excluded.lines) > length(lines)')
    .bind(ask.film, ask.at[0], today(), JSON.stringify([...got.values()])).run();
}

/** Belongs to the English line, so that the app notices if a translation is for another text. */
function mark(line) {
  let h = 0x811c9dc5;
  for (const b of new TextEncoder().encode(line)) h = Math.imul(h ^ b, 0x01000193);
  return (h >>> 0).toString(16).padStart(8, '0');
}

/** Counts, so that one person cannot use up everything and the key has a limit of its own. */
async function allowed(request, env, ctx) {
  try {
    const db = await database(env);
    if (!db) return true;
    const day = today();
    const ip = request.headers.get('cf-connecting-ip') ?? '';
    // Addresses are not stored, only something that cannot be turned back and changes daily.
    const hash = await crypto.subtle.digest('SHA-256', new TextEncoder().encode(`${day} ${env.GEMINI_KEY} ${ip}`));
    const who = [...new Uint8Array(hash, 0, 8)].map((b) => b.toString(16).padStart(2, '0')).join('');
    const count = db.prepare('INSERT INTO uses (day, who, n) VALUES (?, ?, 1) ON CONFLICT (day, who) DO UPDATE SET n = n + 1 RETURNING n');
    const [one, all] = await db.batch([count.bind(day, who), count.bind(day, 'all')]);
    if (Math.random() < 0.002) {
      ctx.waitUntil(db.batch([
        db.prepare('DELETE FROM uses WHERE day < ?').bind(day - 2),
        db.prepare('DELETE FROM parts WHERE day < ?').bind(day - 120),
      ]).catch(() => {}));
    }
    return one.results[0].n <= Number(env.PER_PERSON ?? 400) && all.results[0].n <= Number(env.IN_TOTAL ?? 20000);
  } catch (e) {
    // Counting is a precaution. Without it, viewers should still get their film.
    console.error('counting:', e.message);
    return true;
  }
}
