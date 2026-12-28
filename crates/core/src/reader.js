// Runs in a hidden page while the app searches a site. It looks around like a
// person would: where can one search here, and has something been found?
// Without `?.` and `??`, which old phones do not know.
const CH = '__NP_READER__';
if (!window[CH]) {
  const plain = (s) => String(s == null ? '' : s).toLowerCase().replace(/ك/g, 'ک').replace(/[يى]/g, 'ی').replace(/[\u200b-\u200f\u064b-\u0652'’]/g, '').replace(/[^\p{L}\p{N}]+/gu, ' ').trim();
  const SEARCH = /search|query|keyword|find|گەڕان|بگەڕ|بحث|ابحث|جستجو|lêger|\bara\b/i;
  const shown = (e) => { const r = e.getBoundingClientRect(); return r.width > 20 && r.height > 8 && getComputedStyle(e).visibility !== 'hidden'; };
  const about = (e) => [e.type, e.name, e.id, e.placeholder, e.title, e.getAttribute('aria-label'), e.getAttribute('class'), e.getAttribute('role')].join(' ');
  // Also inside web components, which an ordinary query does not enter.
  const all = (what) => {
    const out = [];
    const walk = (r) => { out.push(...r.querySelectorAll(what)); for (const e of r.querySelectorAll('*')) if (e.shadowRoot) walk(e.shadowRoot); };
    walk(document);
    return out;
  };
  const box = () => all('input:not([type]),input[type=text],input[type=search]')
    .filter((i) => !i.disabled && !i.readOnly && i.getAttribute('aria-hidden') !== 'true' && (i.type === 'search' || i.inputMode === 'search' || /^[sqk]$/i.test(i.name) || SEARCH.test(about(i) + ' ' + (i.form ? about(i.form) : ''))))
    .sort((a, b) => shown(b) - shown(a))[0];
  const clicked = new Set();
  // Nothing in a page that nobody sees may make a sound or open windows.
  try { HTMLMediaElement.prototype.play = () => Promise.reject(new DOMException('hidden', 'NotAllowedError')); window.open = () => null; window.alert = window.print = () => {}; } catch {}

  Object.defineProperty(window, CH, { value: {
    look(words) {
      const w = plain(words).split(' ').filter((x) => !['', 'the', 'a', 'of'].includes(x));
      const need = w.length < 3 ? w.length : w.length - 1;
      let links = 0, hits = 0;
      for (const a of all('a[href]')) {
        links++;
        if (hits > 40) continue;
        let path = String(a.pathname || '');
        try { path = decodeURIComponent(path); } catch {}
        const img = a.querySelector('img');
        const t = plain([a.textContent.slice(0, 400), a.title, a.getAttribute('aria-label'), img && img.alt, path].join(' '));
        if (w.filter((x) => t.includes(x)).length >= need) hits++;
      }
      return { url: location.href, ready: document.readyState === 'complete', links, hits };
    },
    html() {
      // Written out by hand, so that web components are included and nothing in the page is touched.
      const KEEP = /^(href|src|srcset|data-.*|alt|title|style|aria-label|type|name|property|content|value|action|method|role|class|id|rel)$/;
      const SKIP = /^(style|svg|noscript|iframe|template|canvas|video)$/;
      const safe = (s) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/"/g, '&quot;');
      let size = 0;
      const write = (n) => {
        if (size > 4e6) return '';
        if (n.nodeType === 3) { size += n.data.length; return safe(n.data); }
        if (n.nodeType !== 1) return '';
        const tag = n.localName;
        if (SKIP.test(tag)) return '';
        if (tag === 'script') return n.type === 'application/ld+json' ? `<script type="application/ld+json">${n.textContent}</script>` : '';
        let head = '<' + tag;
        for (const a of n.attributes) if (KEEP.test(a.name) && a.value.length < 2000) head += ` ${a.name}="${safe(a.value)}"`;
        size += head.length;
        if (/^(img|input|meta|link|br|source|hr)$/.test(tag)) return head + '>';
        return `${head}>${[...(n.shadowRoot ? n.shadowRoot.childNodes : []), ...n.childNodes].map(write).join('')}</${tag}>`;
      };
      return write(document.documentElement);
    },
    /** Types the words into the site's search box, or takes the next step towards one. */
    ask(words) {
      const i = box();
      if (i) {
        i.focus();
        Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(i, words);
        for (const t of ['input', 'change']) i.dispatchEvent(new Event(t, { bubbles: true, composed: true }));
        const from = location.href;
        // Some sites answer while one types, some after Enter, some only when the form is sent.
        setTimeout(() => {
          const key = { key: 'Enter', code: 'Enter', keyCode: 13, which: 13, bubbles: true, cancelable: true, composed: true };
          const free = ['keydown', 'keypress', 'keyup'].map((t) => i.dispatchEvent(new KeyboardEvent(t, key))).every(Boolean);
          setTimeout(() => {
            if (!free || location.href !== from || !i.isConnected) return;
            if (i.form) { try { i.form.requestSubmit(); } catch { i.form.submit(); } return; }
            // No form and no answer to Enter: the button beside the box.
            for (let e = i.parentElement, n = 0; e && n < 3; e = e.parentElement, n++) {
              const go = [...e.querySelectorAll('button,[role=button],[class*=icon i],[class*=btn i]')].find((x) => x !== i && !/cancel|close|clear|remove/i.test(about(x)));
              if (go) { go.click(); return; }
            }
          }, 500);
        }, 250);
        return 'typed';
      }
      const link = all('a[href]').find((a) => a.host === location.host && /\/(search|find|گەڕان)\/?$/i.test(decodeURI(a.pathname)) && a.pathname !== location.pathname);
      if (link) return link.href;
      // The smallest first: the magnifying glass, rather than the bar that holds it.
      const area = (e) => { const r = e.getBoundingClientRect(); return r.width * r.height; };
      const opener = all('button,[role=button],a,summary,label,[class*=search i],[id*=search i]').filter((e) => !clicked.has(e) && SEARCH.test(about(e)) && shown(e) && area(e) < 40000).sort((a, b) => area(a) - area(b))[0];
      if (!opener) return '';
      clicked.add(opener);
      for (const t of ['pointerdown', 'mousedown', 'pointerup', 'mouseup']) opener.dispatchEvent(new (t[0] === 'p' ? PointerEvent : MouseEvent)(t, { bubbles: true, cancelable: true, composed: true, button: 0 }));
      opener.click();
      return 'opened';
    },
  } });
}
