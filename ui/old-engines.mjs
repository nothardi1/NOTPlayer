// Phones without Google keep the web engine they were sold with for years. For
// those before Chromium 111, the build adds `old.css`: the same styles in terms
// that Chromium 70 understands. `public/start.js` swaps it in where it is needed.
import postcss from 'postcss';
import { transform } from 'lightningcss';

/** Splits "a, b(c, d)" at the outer commas. */
function parts(text) {
  const out = [''];
  let depth = 0;
  for (const c of text) {
    if (c === '(') depth++;
    if (c === ')') depth--;
    if (c === ',' && !depth) out.push('');
    else out[out.length - 1] += c;
  }
  return out.map((p) => p.trim());
}
/** Replaces every call of `name`. */
function calls(value, name, by) {
  // Not the end of a longer name, such as `minmax`.
  const start = new RegExp(`(?<![\\w-])${name}\\(`);
  for (let at; (at = value.search(start)) >= 0;) {
    let end = at + name.length, depth = 0;
    do { if (value[end] === '(') depth++; if (value[end] === ')') depth--; end++; } while (depth);
    value = value.slice(0, at) + by(parts(value.slice(at + name.length + 1, end - 1))) + value.slice(end);
  }
  return value;
}
// Inside these functions one may calculate without saying so.
const whole = (v) => (/^[^(]*\s[-+*/]\s/.test(v) ? `calc(${v})` : v);
const simpler = (value) => {
  let v = value;
  // On a phone the smallest size of the three is the one that applies.
  v = calls(v, 'clamp', (a) => whole(a[0]));
  v = calls(v, 'max', (a) => whole(a[0]));
  v = calls(v, 'min', (a) => whole(a.find((x) => /%|vw/.test(x)) ?? a[0]));
  return calls(v, 'color-mix', (a) => {
    const [, color, share] = /^(.*?)\s+([\d.]+)%$/.exec(a[1]) ?? [, a[1], 50];
    return a[2] === 'transparent' ? `rgba(130,142,178,${share / 100})` : color;
  });
};

export function forOldEngines(css) {
  const root = postcss.parse(css);
  root.walkRules((rule) => {
    if (rule.parent.type === 'atrule' && /keyframes/.test(rule.parent.name)) return;
    const known = parts(rule.selector.replace(/:where\(([^()]*)\)/g, '$1')).filter((s) => !/:focus-visible|:has\(/.test(s));
    if (known.length) rule.selector = known.join(',');
    else rule.remove();
  });
  root.walkDecls((d) => {
    const v = simpler(d.value);
    if (v !== d.value) d.value = v;
    if (d.prop === 'aspect-ratio') {
      const [w, h = 1] = d.value.split('/').map(Number);
      d.parent.after(postcss.rule({ selector: d.parent.selectors.map((s) => s + '::before').join(',') }).append({ prop: 'content', value: '""' }, { prop: 'display', value: 'block' }, { prop: 'padding-top', value: `${(h / w) * 100}%` }));
      d.remove();
    }
  });
  // Buttons could not be grids before Chromium 83. One centred column works as a flex box too.
  root.walkRules((rule) => {
    const own = Object.fromEntries(rule.nodes.filter((d) => d.type === 'decl').map((d) => [d.prop, d]));
    const centred = (name) => own[name]?.value === 'center';
    if (!/^(inline-)?grid$/.test(own.display?.value) || !(centred('place-items') || centred('justify-items')) || Object.keys(own).some((p) => p.startsWith('grid'))) return;
    own.display.value = own.display.value.replace('grid', 'flex');
    rule.append({ prop: 'flex-direction', value: 'column' }, { prop: 'align-items', value: 'center' });
    if (centred('place-items') || centred('place-content')) rule.append({ prop: 'justify-content', value: 'center' });
    for (const p of ['place-items', 'justify-items', 'place-content']) own[p]?.remove();
  });
  // Space between the items of a flex box has to come from the items themselves.
  const boxes = new Map();
  root.walkRules((rule) => {
    const own = {};
    rule.each((d) => { if (d.type === 'decl') own[d.prop] = d.value; });
    if (!own.gap && !own['flex-direction'] && !own.display) return;
    for (const s of rule.selectors) {
      const b = { ...boxes.get(s) };
      if (own.display) b.flex = /flex/.test(own.display);
      if (own['flex-direction']) b.way = own['flex-direction'];
      if (own['flex-wrap']) b.wrap = own['flex-wrap'] === 'wrap';
      if (own.gap) b.gap = own.gap.split(/\s+(?![^(]*\))/);
      if (b.flex && b.gap) {
        const [row, column = row] = b.gap;
        const way = b.way ?? 'row';
        const side = { row: '-webkit-margin-end', 'row-reverse': '-webkit-margin-start', column: 'margin-bottom', 'column-reverse': 'margin-top' }[way];
        // An icon beside bare text is the only element, and still needs its distance.
        const space = postcss.rule({ selector: `${s}>:not(:last-child)${way === 'row' ? `,${s}>svg:first-child` : ''}` });
        if (b.side && b.side !== side) space.append({ prop: b.side, value: '0' });
        space.append({ prop: side, value: way.startsWith('column') ? row : column });
        rule.after(space);
        if (b.wrap && way.startsWith('row')) rule.after(postcss.rule({ selector: `${s}>*` }).append({ prop: 'margin-bottom', value: row }));
        b.side = side;
      }
      boxes.set(s, b);
    }
    if (rule.selectors.every((s) => boxes.get(s)?.flex)) rule.each((d) => { if (d.prop === 'gap') d.remove(); });
  });
  return transform({ filename: 'old.css', code: Buffer.from(root.toString()), minify: true, targets: { chrome: 70 << 16 } }).code.toString();
}

export const oldEngines = () => ({
  name: 'old-engines',
  apply: 'build',
  enforce: 'post',
  generateBundle(_, bundle) {
    const css = Object.values(bundle).filter((f) => f.type === 'asset' && f.fileName.endsWith('.css')).map((f) => String(f.source)).join('\n');
    // Its place is one folder higher than that of the original.
    this.emitFile({ type: 'asset', fileName: 'old.css', source: forOldEngines(css).replace(/url\((["']?)\.\//g, 'url($1/assets/') });
  },
});
