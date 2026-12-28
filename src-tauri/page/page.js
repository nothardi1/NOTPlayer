// Runs at document start in every frame of a page opened inside NOTPlayer.
// It notices subtitles the page loads and draws Kurdish ones over the video.
// It cannot call the app: the app asks questions through `window[CH]`.
(() => {
  'use strict';
  const CH = '__NP_CHANNEL__';
  if (window[CH]) return;
  const isTop = window.top === window;
  const MAX_TRACKS = 60;

  // ------------------------------------------------------------------ frames
  const say = (target, body) => { try { target.postMessage({ [CH]: body }, '*'); } catch {} };
  const toChildren = (body) => { for (let i = 0; i < window.frames.length; i++) say(window.frames[i], body); };
  const toTop = (body) => (isTop ? onTop(body) : say(window.top, body));

  // -------------------------------------------------- top frame: what we know
  const tracks = new Map(); // id -> { label, lang, cues | raw }
  let video = null;         // latest { time, duration, paused, poster }
  const played = new Map(); // frame -> milliseconds a video really played there
  let shown = null;         // last "show" message, repeated to frames that load later

  function onTop(m) {
    if (m.type === 'track') {
      if (!tracks.has(m.id) && tracks.size >= MAX_TRACKS) return;
      tracks.set(m.id, m.track);
    } else if (m.type === 'video') {
      const { frame, played: ms, ...rest } = m.video;
      video = rest;
      if (played.has(frame) || played.size < 200) played.set(frame, ms);
    } else if (m.type === 'hello') {
      if (shown) apply(shown);
      if (goingOn) goOn(goingOn);
    }
  }

  window.addEventListener('message', (e) => {
    const m = e.data && typeof e.data === 'object' && e.data[CH];
    if (!m) return;
    e.stopImmediatePropagation();
    if (m.type === 'show') apply(m);
    else if (m.type === 'patch') patch(m);
    else if (m.type === 'resume') goOn(m);
    else if (isTop) onTop(m);
  }, true);

  // ------------------------------------------------------- finding subtitles
  let nextId = 0;
  const frameId = Math.random().toString(36).slice(2, 8);
  const newId = () => frameId + '-' + nextId++;
  const SUB_URL = /\.(srt|vtt|ass|ssa)(\?|#|$)|\/api\/timedtext|[?&](format|fmt)=(srt|vtt|json3)/i;
  const seenRaw = new Set();

  function langOf(url) {
    const m = /[?&](?:lang|language|tlang)=([a-z]{2,3})/i.exec(url) || /[._\/-](en|eng|english|ar|ara|ku|ckb)[._\/-]/i.exec(url);
    return m ? m[1].toLowerCase().slice(0, 2) : '';
  }

  function onSubtitleText(url, text) {
    if (!text || text.length < 60 || text.length > 5e6) return;
    const key = url.split('#')[0];
    if (seenRaw.has(key)) return;
    let track = null;
    if (text[0] === '{' && text.includes('"events"')) {
      try {
        const cues = JSON.parse(text).events
          .filter((ev) => ev.segs)
          .map((ev) => ({
            start: ev.tStartMs,
            end: ev.tStartMs + (ev.dDurationMs || 2000),
            text: ev.segs.map((s) => s.utf8 || '').join('').trim(),
          }))
          .filter((c) => c.text);
        if (cues.length) track = { cues };
      } catch {}
    } else if (text.includes('-->') || text.includes('Dialogue:')) {
      track = { raw: text };
    }
    if (!track) return;
    seenRaw.add(key);
    let label = '';
    try { label = decodeURIComponent(new URL(url, location.href).pathname.split('/').pop() || ''); } catch {}
    toTop({ type: 'track', id: newId(), track: { ...track, label: label.slice(0, 80), lang: langOf(url) } });
  }

  const urlOf = (x) => (typeof x === 'string' ? x : x && (x.url || x.href)) || '';
  try {
    window.fetch = new Proxy(window.fetch, {
      apply(target, self, args) {
        const p = Reflect.apply(target, self, args);
        const url = urlOf(args[0]);
        if (SUB_URL.test(url)) {
          p.then((r) => r.ok && r.clone().text().then((t) => onSubtitleText(url, t))).catch(() => {});
        }
        return p;
      },
    });
    XMLHttpRequest.prototype.open = new Proxy(XMLHttpRequest.prototype.open, {
      apply(target, xhr, args) {
        const url = String(args[1] || '');
        if (SUB_URL.test(url)) {
          xhr.addEventListener('load', () => {
            try {
              const b = xhr.response;
              if (typeof b === 'string') onSubtitleText(url, b);
              else if (b instanceof ArrayBuffer) onSubtitleText(url, new TextDecoder().decode(b));
              else if (b && xhr.responseType === 'json') onSubtitleText(url, JSON.stringify(b));
            } catch {}
          }, { once: true });
        }
        return Reflect.apply(target, xhr, args);
      },
    });
  } catch {}

  // Tracks that belong to the <video> element itself, including live ones that
  // keep growing while the video plays.
  const trackIds = new WeakMap();
  const trackSizes = new WeakMap();
  const cueText = (c) => (c.text || '').replace(/<[^>]*>/g, '').trim();

  function readTracks(v) {
    for (const t of v.textTracks) {
      if (t === ownTrack || !/^(subtitles|captions)$/.test(t.kind)) continue;
      if (t.mode === 'disabled') t.mode = 'hidden';
      const n = t.cues ? t.cues.length : 0;
      if (!n || trackSizes.get(t) === n) continue;
      trackSizes.set(t, n);
      if (!trackIds.has(t)) trackIds.set(t, newId());
      const cues = [];
      for (const c of t.cues) {
        const text = cueText(c);
        if (text && isFinite(c.endTime)) cues.push({ start: Math.round(c.startTime * 1000), end: Math.round(c.endTime * 1000), text });
      }
      if (cues.length) toTop({ type: 'track', id: trackIds.get(t), track: { cues, label: t.label || '', lang: (t.language || '').slice(0, 2).toLowerCase() } });
    }
  }

  // ------------------------------------------------------------- the video
  let main = null;
  const area = (v) => { const r = v.getBoundingClientRect(); return r.width * r.height; };
  function consider(e) {
    const v = e.target;
    if (!(v instanceof HTMLVideoElement)) return;
    if (!main || !main.isConnected || (v !== main && area(v) > area(main) * 1.2)) {
      main = v;
      toTop({ type: 'hello' });
    }
    if (v === main) { readTracks(v); count(e.type); report(); resume(); }
  }

  // How long it really played, so that jumps and pauses do not count.
  let ran = 0, since = 0;
  function count(event) {
    const now = performance.now();
    // While playing, `timeupdate` comes several times a second. A longer gap was a pause or a sleeping computer.
    if (since) ran += Math.min(now - since, 6000);
    since = main.paused || event === 'pause' ? 0 : now;
  }

  // Goes on where the viewer stopped, once, and only in the same video.
  let from = null;
  function resume() {
    if (!from || !isFinite(main.duration) || Math.abs(main.duration * 1000 - from.duration) > 4000) return;
    const at = from.time / 1000;
    from = null;
    if (main.currentTime < at - 5) try { main.currentTime = at; } catch {}
  }
  // Media events do not bubble, but they can be captured.
  for (const ev of ['loadedmetadata', 'playing', 'pause', 'seeked', 'durationchange']) document.addEventListener(ev, consider, true);
  let lastTick = 0;
  document.addEventListener('timeupdate', (e) => {
    if (e.timeStamp - lastTick < 1500) return;
    lastTick = e.timeStamp;
    consider(e);
  }, true);
  function report() {
    toTop({ type: 'video', video: { time: Math.round(main.currentTime * 1000), duration: isFinite(main.duration) ? Math.round(main.duration * 1000) : 0, paused: main.paused, poster: (main.poster || '').slice(0, 1500), frame: frameId, played: Math.round(ran) } });
  }

  // ------------------------------------------------------ drawing subtitles
  let cues = [], opts = { size: 1, shift: 0, position: 8 }, timer = 0;
  let host = null, box = null, line = null, ownTrack = null, ownCues = [], fontReady = false, current = null;

  function apply(m) {
    if (isTop) shown = m;
    toChildren(m);
    if (m.cues) cues = m.cues;
    if (m.opts) opts = { ...opts, ...m.opts };
    if (m.font && !fontReady) {
      fontReady = true;
      try {
        const face = new FontFace('NOTPlayer Subs', Uint8Array.from(atob(m.font), (c) => c.charCodeAt(0)).buffer);
        face.load().then((f) => document.fonts.add(f)).catch(() => {});
      } catch {}
    }
    current = null;
    clearOwnTrack();
    if (cues.length && !timer) timer = setInterval(draw, 100);
    if (!cues.length) { clearInterval(timer); timer = 0; if (host) host.remove(); }
    else draw();
  }

  /** New text for single lines. Cheap enough to do while the film plays. */
  function patch(m) {
    toChildren(m);
    for (const [i, text] of m.lines) {
      if (!cues[i]) continue;
      cues[i].text = text;
      if (ownCues[i]) ownCues[i].text = nativeText(text);
    }
    if (cues.length) draw();
  }

  function textAt(ms) {
    let lo = 0, hi = cues.length;
    while (lo < hi) { const mid = (lo + hi) >> 1; if (cues[mid].start <= ms) lo = mid + 1; else hi = mid; }
    const out = [];
    for (let i = lo - 1; i >= 0 && i > lo - 5; i--) if (cues[i].end > ms) out.unshift(cues[i].text);
    return out.join('\n');
  }

  function build() {
    host = document.createElement('div');
    host.style.cssText = 'all:initial;position:fixed;z-index:2147483647;pointer-events:none;display:flex;justify-content:center;align-items:flex-end;';
    const root = host.attachShadow({ mode: 'closed' });
    line = document.createElement('div');
    line.dir = 'auto';
    line.style.cssText = "font-family:'NOTPlayer Subs','Noto Sans Arabic','Segoe UI',Tahoma,sans-serif;font-weight:600;line-height:1.55;color:#fff;text-align:center;white-space:pre-line;max-width:86%;padding:.05em .5em .12em;border-radius:.3em;background:rgba(8,10,14,.62);text-shadow:0 1px 3px rgba(0,0,0,.9);";
    root.append(line);
    box = host;
  }

  function draw() {
    if (!main || !main.isConnected) { if (host) host.style.display = 'none'; return; }
    const full = document.fullscreenElement || document.webkitFullscreenElement;
    // Nothing can be drawn over a video that is itself full screen, so the
    // browser's own subtitle track is used there.
    if (full === main) { host && (host.style.display = 'none'); nativeTrack(); return; }
    clearOwnTrack();
    const text = textAt(main.currentTime * 1000 - opts.shift);
    if (!host) build();
    const parent = full || document.documentElement;
    if (host.parentNode !== parent) parent.append(host);
    const r = main.getBoundingClientRect();
    if (!text || r.width < 120) { box.style.display = 'none'; current = text; return; }
    box.style.display = 'flex';
    const s = box.style;
    s.left = r.left + 'px';
    s.top = r.top + 'px';
    s.width = r.width + 'px';
    s.height = r.height * (1 - opts.position / 100) + 'px';
    line.style.fontSize = Math.max(14, Math.min(r.height, r.width * 0.5625) * 0.044 * opts.size) + 'px';
    if (text !== current) { line.textContent = text; current = text; }
  }

  const nativeText = (t) => (/[\u0600-\u06ff]/.test(t) ? '\u202B' + t.replace(/\n/g, '\n\u202B') : t);
  function nativeTrack() {
    if (ownTrack) return;
    ownTrack = main.addTextTrack('subtitles', 'کوردی', 'ckb');
    for (const [i, c] of cues.entries()) {
      try {
        const cue = new VTTCue((c.start + opts.shift) / 1000, (c.end + opts.shift) / 1000, nativeText(c.text));
        cue.line = -2;
        ownTrack.addCue(cue);
        ownCues[i] = cue;
      } catch {}
    }
    ownTrack.mode = 'showing';
  }
  function clearOwnTrack() {
    if (!ownTrack) return;
    ownTrack.mode = 'hidden';
    while (ownTrack.cues && ownTrack.cues.length) ownTrack.removeCue(ownTrack.cues[0]);
    ownTrack.mode = 'disabled';
    ownTrack = null;
    ownCues = [];
  }

  let goingOn = null;
  function goOn(m) {
    if (isTop) goingOn = m;
    toChildren(m);
    from = m.from;
    if (main) resume();
  }

  // -------------------------------------------- which film is this page about?
  const start = location.href.split('#')[0];
  // No `?.` or `??` in this file: old phones do not know them.
  const cut = (s, n = 300) => String(s == null ? '' : s).replace(/\s+/g, ' ').trim().slice(0, n);
  function items() {
    const out = [];
    const number = (v) => { const n = parseInt(v, 10); return n >= 0 && n < 1e5 ? n : null; };
    const walk = (o, depth) => {
      if (!o || typeof o !== 'object' || depth > 4 || out.length > 20) return;
      if (Array.isArray(o)) return o.forEach((x) => walk(x, depth + 1));
      const kind = [].concat(o['@type'] || []).join(' ');
      if (/Movie|TVSeries|TVSeason|Episode/.test(kind)) {
        const image = [].concat(o.image || [])[0];
        const [series, season] = [o.partOfSeries || {}, o.partOfSeason || {}];
        out.push({ kind: cut(kind, 60), name: cut(o.name), image: cut((image && image.url) || image, 1500), series: cut(series.name), season: number(season.seasonNumber == null ? o.seasonNumber : season.seasonNumber), episode: number(o.episodeNumber) });
      }
      for (const k of ['@graph', 'mainEntity', 'itemReviewed']) walk(o[k], depth + 1);
    };
    for (const s of document.querySelectorAll('script[type="application/ld+json"]')) {
      if (s.textContent.length < 3e5) try { walk(JSON.parse(s.textContent), 0); } catch {}
    }
    return out;
  }
  /** The tallest picture near the top that has the shape of a film poster. */
  function picture() {
    let best = '', most = 0;
    for (const i of [...document.images].slice(0, 150)) {
      const [w, h] = [i.naturalWidth, i.naturalHeight], r = i.getBoundingClientRect();
      if (w < 120 || h < w * 1.2 || h > w * 1.9 || r.width < 60 || r.top + scrollY > 1600) continue;
      if (r.width * r.height > most * 1.3) { most = r.width * r.height; best = i.currentSrc || i.src; }
    }
    return cut(best, 1500);
  }
  function about() {
    const meta = {};
    for (const m of document.querySelectorAll('meta[property^="og:"],meta[name^="og:"],meta[name^="twitter:"],meta[property^="twitter:"]')) {
      const k = (m.getAttribute('property') || m.name).toLowerCase();
      if (!(k in meta)) meta[k] = cut(m.content, 1500);
    }
    const title = cut(document.title);
    const heading = document.querySelector('h1');
    // A page that goes on to another film without loading often forgets to change what it says about itself.
    const old = location.href.split('#')[0] !== start && !(meta['og:title'] && title.includes(meta['og:title']));
    return { url: location.href, title, heading: cut(heading && heading.textContent), meta: old ? {} : meta, items: old ? [] : items(), poster: (video && video.poster) || '', picture: picture() };
  }

  // -------------------------------------------------- questions from the app
  const size = (t) => (t.cues ? t.cues.length : (t.raw.match(/-->|Dialogue:/g) || []).length);
  const api = Object.freeze({
    status: () => ({ video, tracks: [...tracks].map(([id, t]) => ({ id, label: t.label, lang: t.lang, count: size(t) })), played: [...played.values()].reduce((a, b) => a + b, 0), page: frameId, url: location.href, title: cut(document.title) }),
    about,
    resume: (time, duration) => { goOn({ type: 'resume', from: { time, duration } }); return true; },
    track: (id) => tracks.get(id) || null,
    show: (m) => { apply({ type: 'show', cues: m.cues, opts: m.opts, font: m.font }); return true; },
    patch: (lines) => { patch({ type: 'patch', lines }); return true; },
    names: () => {
      const classes = new Set(), ids = new Set();
      for (const el of document.querySelectorAll('[class],[id]')) {
        if (el.id) ids.add(el.id);
        for (const c of el.classList) classes.add(c);
        if (classes.size + ids.size > 6000) break;
      }
      return { classes: [...classes], ids: [...ids] };
    },
    exitFullscreen: () => { document.fullscreenElement && document.exitFullscreen().catch(() => {}); return true; },
  });
  Object.defineProperty(window, CH, { value: api, enumerable: false });
})();
