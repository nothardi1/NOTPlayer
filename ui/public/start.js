/* Runs before the app itself, on web engines as old as Chromium 70, so it is
 * written without anything newer. It adds what they lack, gives them the styles
 * they understand, and explains itself if the app still cannot start. */
(function () {
  var w = window;
  if (!w.globalThis) w.globalThis = w;
  function add(to, name, f) {
    if (!(name in to)) Object.defineProperty(to, name, { value: f, writable: true, configurable: true });
  }
  add(Array.prototype, 'toSorted', function (by) { return Array.prototype.slice.call(this).sort(by); });
  add(Array.prototype, 'at', function (i) { return this[i < 0 ? this.length + i : i]; });
  add(String.prototype, 'at', function (i) { return this.charAt(i < 0 ? this.length + i : i) || undefined; });
  add(String.prototype, 'replaceAll', function (what, by) {
    return what instanceof RegExp ? this.replace(what, by) : this.replace(new RegExp(String(what).replace(/[.*+?^${}()|[\]\\]/g, '\\$&'), 'g'), by);
  });
  add(Object, 'hasOwn', function (o, k) { return Object.prototype.hasOwnProperty.call(o, k); });
  add(Object, 'fromEntries', function (list) { var o = {}; Array.from(list).forEach(function (e) { o[e[0]] = e[1]; }); return o; });
  add(Promise, 'allSettled', function (list) {
    return Promise.all(Array.from(list).map(function (p) {
      return Promise.resolve(p).then(function (v) { return { status: 'fulfilled', value: v }; }, function (e) { return { status: 'rejected', reason: e }; });
    }));
  });
  add(w, 'queueMicrotask', function (f) { Promise.resolve().then(f); });
  add(w, 'structuredClone', function copy(v) {
    if (!v || typeof v !== 'object') return v;
    if (v instanceof Date) return new Date(v.getTime());
    if (Array.isArray(v)) return v.map(copy);
    if (v instanceof Map) return new Map(Array.from(v).map(copy));
    if (v instanceof Set) return new Set(Array.from(v).map(copy));
    var o = {};
    Object.keys(v).forEach(function (k) { o[k] = copy(v[k]); });
    return o;
  });

  var fits = false;
  try { fits = CSS.supports('selector(:where(a))') && CSS.supports('color', 'color-mix(in srgb, red, red)'); } catch (e) { /* older still */ }
  if (!fits) {
    document.documentElement.className += ' old';
    Array.prototype.forEach.call(document.querySelectorAll('link[rel=stylesheet]'), function (l) { l.href = '/old.css'; });
  }

  function explain() {
    var app = document.getElementById('app');
    if (!app || app.children.length || document.getElementById('too-old')) return;
    var engine = (/Chrom(?:e|ium)\/(\d+)/.exec(navigator.userAgent) || [])[1] || '?';
    var box = document.createElement('div');
    box.id = 'too-old';
    box.style.cssText = 'padding:4rem 1.5rem;font:18px/1.9 sans-serif;color:#f4f6fd;background:#0b1020;min-height:100vh;box-sizing:border-box;direction:rtl';
    box.innerHTML = '<b style="font-size:22px">ئەپەکە لەم مۆبایلەدا نەکرایەوە</b><p>بزوێنەری وێبی مۆبایلەکە زۆر کۆنە (وەشانی <bdi>' + engine + '</bdi>). لە AppGallery یان Play Store بگەڕێ بۆ <bdi>HUAWEI WebView</bdi> یان <bdi>Android System WebView</bdi>، نوێی بکەرەوە و دووبارە ئەپەکە بکەرەوە.</p>';
    document.body.appendChild(box);
  }
  w.addEventListener('error', function () { setTimeout(explain, 1500); });
  setTimeout(explain, 12000);
})();
