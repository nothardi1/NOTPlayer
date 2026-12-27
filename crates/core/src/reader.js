// Runs in a hidden page while the app searches a site. It looks around like a
// person would: where can one search here, and has something been found?
const CH = '__NP_READER__';
if (!window[CH]) {
  const plain = (s) => String(s ?? '').toLowerCase().replace(/ك/g, 'ک').replace(/[يى]/g, 'ی').replace(/[\u200b-\u200f\u064b-\u0652'’]/g, '').replace(/[^\p{L}\p{N}]+/gu, ' ').trim();
  const SEARCH = /search|query|keyword|find|گەڕان|بگەڕ|بحث|ابحث|جستجو|lêger|\bara\b/i;
  const shown = (e) => { const r = e.getBoundingClientRect(); return r.width > 20 && r.height > 8 && getComputedStyle(e).visibility !== 'hidden'; };
  const about = (e) => [e.type, e.name, e.id, e.placeholder, e.title, e.getAttribute('aria-label'), e.getAttribute('class'), e.getAttribute('role')].join(' ');
  const box = () => [...document.querySelectorAll('input:not([type]),input[type=text],input[type=search]')]
    .filter((i) => !i.disabled && !i.readOnly && (i.type === 'search' || /^[sqk]$/i.test(i.name) || SEARCH.test(about(i) + ' ' + (i.form ? about(i.form) : ''))))
    .sort((a, b) => shown(b) - shown(a))[0];
  const clicked = new Set();
  // Nothing in a page that nobody sees may make a sound or open windows.
  try { HTMLMediaElement.prototype.play = () => Promise.reject(new DOMException('hidden', 'NotAllowedError')); window.open = () => null; window.alert = window.print = () => {}; } catch {}

  Object.defineProperty(window, CH, { value: {
    look(words) {
      const w = plain(words).split(' ').filter((x) => !['', 'the', 'a', 'of'].includes(x));
      const need = w.length < 3 ? w.length : w.length - 1;
      let links = 0, hits = 0;
      for (const a of document.links) {
        links++;
        if (hits > 40) continue;
        let path = a.pathname;
        try { path = decodeURIComponent(path); } catch {}
        const t = plain([a.textContent.slice(0, 400), a.title, a.getAttribute('aria-label'), a.querySelector('img')?.alt, path].join(' '));
        if (w.filter((x) => t.includes(x)).length >= need) hits++;
      }
      return { url: location.href, ready: document.readyState === 'complete', links, hits };
    },
    html() {
      const copy = document.documentElement.cloneNode(true);
      for (const e of copy.querySelectorAll('script:not([type="application/ld+json"]),style,svg,noscript,iframe,template')) e.remove();
      return copy.outerHTML.slice(0, 5e6);
    },
    /** Types the words into the site's search box, or takes the next step towards one. */
    ask(words) {
      const i = box();
      if (i) {
        i.focus();
        Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(i, words);
        for (const t of ['input', 'change']) i.dispatchEvent(new Event(t, { bubbles: true }));
        const from = location.href;
        // Some sites answer while one types, some after Enter, some only when the form is sent.
        setTimeout(() => {
          const key = { key: 'Enter', code: 'Enter', keyCode: 13, which: 13, bubbles: true, cancelable: true };
          const free = ['keydown', 'keypress', 'keyup'].map((t) => i.dispatchEvent(new KeyboardEvent(t, key))).every(Boolean);
          setTimeout(() => { if (free && i.form && location.href === from && i.isConnected) try { i.form.requestSubmit(); } catch { i.form.submit(); } }, 500);
        }, 250);
        return 'typed';
      }
      const link = [...document.links].find((a) => a.host === location.host && /\/(search|find|گەڕان)\/?$/i.test(decodeURI(a.pathname)) && a.pathname !== location.pathname);
      if (link) return link.href;
      const opener = [...document.querySelectorAll('button,[role=button],a,summary,label,[class*=search i]')].find((e) => !clicked.has(e) && SEARCH.test(about(e)) && shown(e));
      if (!opener) return '';
      clicked.add(opener);
      opener.click();
      return 'opened';
    },
  } });
}
