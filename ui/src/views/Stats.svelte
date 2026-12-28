<script lang="ts">
  import { onMount } from 'svelte';
  import { period, reach, scale, totals, type Span } from '../lib/days';
  import { library } from '../lib/library.svelte';
  import { app } from '../lib/state.svelte';
  import { num, span as words } from '../lib/text';
  import Icon from '../parts/Icon.svelte';
  import Poster from '../parts/Poster.svelte';

  onMount(() => { library.loadDays(); });

  let of = $state<Span>('week');
  let back = $state(0);
  let chosen = $state<number | null>(null);
  let pointed = $state<number | null>(null);
  let all = $state(false);
  // To keep the label of a column inside the diagram.
  let [width, tipWidth] = $state([0, 0]);
  const spans: { id: Span; label: string; before: string }[] = [
    { id: 'week', label: 'هەفتە', before: 'هەفتەی پێشوو' }, { id: 'month', label: 'مانگ', before: 'مانگی پێشوو' }, { id: 'year', label: 'ساڵ', before: 'ساڵی پێشوو' },
  ];

  const p = $derived(period(library.days, of, back));
  const farthest = $derived(reach(library.days, of));
  const axis = $derived(scale(Math.max(...p.columns.map((c) => c.ms))));
  const lines = $derived(Array.from({ length: Math.round(axis.top / axis.step) }, (_, i) => (i + 1) * axis.step));
  const shown = $derived(chosen === null ? null : p.columns[chosen]!);
  const tip = $derived(pointed ?? chosen);
  const titles = $derived(totals(library.days, shown?.dates ?? p.dates));
  const here = $derived(shown?.ms ?? p.ms);
  const kinds = $derived([
    { id: 'film', label: 'فیلم', ms: titles.filter((t) => t.key && !t.series).reduce((n, t) => n + t.ms, 0) },
    { id: 'series', label: 'زنجیرە', ms: titles.filter((t) => t.series).reduce((n, t) => n + t.ms, 0) },
    { id: 'other', label: 'ڤیدیۆی تر', ms: titles.find((t) => !t.key)?.ms ?? 0 },
  ].filter((k) => k.ms > 0));

  const busy = $derived(p.dates.map((d) => ({ d, ms: totals(library.days, [d]).reduce((n, t) => n + t.ms, 0) })).filter((x) => x.ms > 0));
  const best = $derived(busy.reduce<{ d: string; ms: number } | null>((a, b) => (a && a.ms >= b.ms ? a : b), null));
  const everything = $derived(totals(library.days, p.dates).filter((t) => t.key));
  const change = $derived(p.before === null ? null : p.ms - p.before);
  const undated = $derived(library.milliseconds - Object.values(library.days).reduce((n, d) => n + Object.values(d).reduce((m, w) => m + w.ms, 0), 0));

  function look(s: Span, at = 0) { of = s; back = at; chosen = pointed = null; all = false; }
  function openMonth() {
    const [y, m] = shown!.dates[0]!.split('-').map(Number) as [number, number];
    const now = new Date();
    look('month', (now.getFullYear() - y) * 12 + now.getMonth() + 1 - m);
  }
  const dayOf = (date: string) => { const [, m, d] = date.split('-').map(Number); return num(`${d}/${m}`); };
  const parts = (ms: number) => { const m = Math.floor(ms / 60_000); return [Math.floor(m / 60), m % 60] as const; };
</script>

{#snippet big(ms: number)}
  {const [h, m] = $derived(parts(ms))}
  {#if h}<b>{num(h)}</b> کاتژمێر{' '}{/if}{#if m || !h}<b>{num(m)}</b> خولەک{/if}
{/snippet}

<div class="stats scroll">
  <header>
    <button class="icon-btn" onclick={() => (app.view = 'home')} aria-label="گەڕانەوە"><Icon name="right" /></button>
    <h1>کاتی سەیرکردن</h1>
  </header>

  <div class="choose">
    <div class="spans" role="group" aria-label="ماوە">{#each spans as s (s.id)}<button aria-pressed={of === s.id} onclick={() => look(s.id)}>{s.label}</button>{/each}</div>
    <div class="when">
      <button class="icon-btn" onclick={() => look(of, back + 1)} disabled={back >= farthest} aria-label="پێشتر"><Icon name="right" size={20} /></button>
      <span aria-live="polite"><b>{p.name}</b>{#if p.name !== p.when}<small>{p.when}</small>{/if}</span>
      <button class="icon-btn" onclick={() => look(of, back - 1)} disabled={back === 0} aria-label="دواتر"><Icon name="left" size={20} /></button>
    </div>
  </div>

  <section class="card">
    <p class="sum">{@render big(p.ms)}</p>
    {#if change !== null && Math.abs(change) >= 60_000}
      <p class="change"><Icon name={change > 0 ? 'more' : 'less'} size={18} /> {words(Math.abs(change))} {change > 0 ? 'زیاتر' : 'کەمتر'} لە {p.unfinished ? `هەمان کاتی ${spans.find((s) => s.id === of)!.before}` : 'ماوەی پێش ئەوە'}</p>
    {/if}
    <div class={['plot', { month: of === 'month' }]} role="group" aria-label="کاتی سەیرکردن، {p.when}" onpointerleave={() => (pointed = null)}>
      <span class="unit" aria-hidden="true">{axis.hours ? 'کاتژمێر' : 'خولەک'}</span>
      <div class="lines" aria-hidden="true">{#each lines as l (l)}<span style:bottom="{(l / axis.top) * 100}%"><b>{num(axis.hours ? l / 3600_000 : l / 60_000)}</b></span>{/each}</div>
      <div class="columns" bind:clientWidth={width}>
        {#each p.columns as c, i (c.name)}
          <button class={{ dim: chosen !== null && chosen !== i }} disabled={c.future} aria-pressed={chosen === i} aria-label="{c.name}: {c.ms ? words(c.ms) : 'هیچ'}"
            onclick={() => { chosen = chosen === i ? null : i; all = false; }} onpointerenter={(e) => { if (e.pointerType === 'mouse') pointed = i; }} onfocus={() => (pointed = i)} onblur={() => (pointed = null)}>
            <i style:height="{(c.ms / axis.top) * 100}%"></i>
          </button>
        {/each}
      </div>
      {#if tip !== null && p.columns[tip]}
        {const c = $derived(p.columns[tip]!)}
        <div class="tip" aria-hidden="true" bind:offsetWidth={tipWidth} style:right="{Math.min(width - tipWidth / 2, Math.max(tipWidth / 2, ((tip + 0.5) / p.columns.length) * width))}px" style:bottom="{(c.ms / axis.top) * 100}%"><b>{c.ms ? words(c.ms) : 'هیچ'}</b><small>{c.name}</small></div>
      {/if}
    </div>
    <div class="labels" aria-hidden="true">{#each p.columns as c, i (c.name)}<span class={{ on: chosen === i }}>{c.label}</span>{/each}</div>
  </section>

  {#if p.ms}
    <dl>
      <div><dt>تێکڕای هەر ڕۆژێک</dt><dd>{words(p.ms / Math.max(1, p.passed))}</dd></div>
      <div><dt>زۆرترین ڕۆژ</dt><dd>{best ? words(best.ms) : ''}</dd><small>{best ? dayOf(best.d) : ''}</small></div>
      <div><dt>ڕۆژانی سەیرکردن</dt><dd>{num(busy.length)} لە {num(p.passed)}</dd></div>
      <div><dt>فیلم و زنجیرە</dt><dd>{num(everything.length)}</dd><small>{num(everything.filter((t) => !t.series).length)} فیلم، {num(everything.filter((t) => t.series).length)} زنجیرە</small></div>
    </dl>

    <section class="card">
      <div class="head">
        <h2>{shown ? shown.name : 'چیت سەیر کردووە'}</h2>
        {#if shown}<span class="tools">{#if of === 'year' && shown.ms}<button class="btn" onclick={openMonth}>ڕۆژەکانی ئەم مانگە</button>{/if}<button class="btn" onclick={() => (chosen = null)}>هەموو ماوەکە</button></span>{/if}
      </div>
      {#if here}
        <div class="split" aria-hidden="true">{#each kinds as k (k.id)}<i class={k.id} style:flex-grow={k.ms}></i>{/each}</div>
        <ul class="kinds">{#each kinds as k (k.id)}<li><i class={k.id}></i><span>{k.label}</span> <b>{words(k.ms)}</b></li>{/each}</ul>
        <ol>
          {#each titles.slice(0, all ? undefined : 6) as t (t.key)}
            {const film = $derived(library.of(t.key))}
            <li><button class="title" disabled={!film} onclick={() => film && app.open(film.url, film.position ? { position: film.position, duration: film.duration } : null)}>
              <span class="small"><Poster image={film?.image ?? ''} page={film?.url ?? ''} name="" /></span>
              <span class="text"><b dir="auto">{t.key ? t.name : 'ڤیدیۆی تر'}</b><span class="share"><i style:width="{(t.ms / titles[0]!.ms) * 100}%"></i></span></span>
              <span class="ms">{words(t.ms)}</span>
            </button></li>
          {/each}
        </ol>
        {#if titles.length > 6 && !all}<button class="btn" onclick={() => (all = true)}>هەموو {num(titles.length)} دانەکە</button>{/if}
      {:else}<p class="none">لەم ماوەیەدا هیچت سەیر نەکردووە.</p>{/if}
    </section>
  {:else}
    <p class="none">{farthest ? 'لەم ماوەیەدا هیچت سەیر نەکردووە.' : 'هەر خولەکێک کە لە ئێستاوە سەیری دەکەیت، ڕۆژ بە ڕۆژ لێرە دەردەکەوێت.'}</p>
  {/if}

  <p class="ever">کۆی گشتی: <b>{words(library.milliseconds)}</b>{#if undated >= 60_000}. {words(undated)}ی پێش ئەوەیە کە ڕۆژەکان تۆمار بکرێن، بۆیە لە دیاگرامەکەدا نییە.{/if}</p>
</div>

<style>
  .stats { --one: #ffb833; --film: #cf8a12; --series: #6f86f5; --rest: #7d88a8; height: 100%; padding: calc(var(--safe-top) + 1.4rem) clamp(1rem, 2.4vw, 2rem) 3rem; display: flex; flex-direction: column; gap: 1.1rem; }
  :global(:root[data-theme='light']) .stats { --one: #c47400; --film: #c47400; --series: #3f58d0; --rest: #7d88a8; }
  .stats > * { flex: none; width: 100%; max-width: 980px; }
  header { display: flex; align-items: center; gap: 0.5rem; }
  .choose { display: flex; align-items: center; justify-content: space-between; flex-wrap: wrap; gap: 0.8rem; }
  .spans { display: flex; padding: 4px; border-radius: 16px; background: var(--card); }
  .spans button { min-width: 84px; min-height: 42px; padding: 0 1rem; border-radius: 12px; color: var(--muted); font-weight: 600; }
  .spans button:hover { color: var(--ink); }
  .spans [aria-pressed='true'] { background: var(--sun); color: var(--on-sun); }
  .spans [aria-pressed='true']:hover { color: var(--on-sun); }
  .when { display: flex; align-items: center; gap: 0.3rem; }
  .when span { min-width: 172px; text-align: center; }
  .when b, .when small { display: block; line-height: 1.45; }
  .when small { color: var(--muted); font-size: 0.88rem; }
  .card { padding: 1.3rem 1.4rem; border-radius: 24px; background: var(--card); }
  .sum { font-size: 1.15rem; font-weight: 600; line-height: 1.3; }
  .sum b { font-size: 3rem; font-weight: 700; }
  .change { display: flex; align-items: center; gap: 0.45rem; margin-top: 0.2rem; color: var(--muted); }

  .plot { position: relative; height: 220px; margin-top: 3.6rem; margin-inline-start: 34px; border-bottom: 1px solid var(--line); }
  .unit { position: absolute; bottom: 100%; right: -34px; margin-bottom: 0.75rem; color: var(--muted); font-size: 0.8rem; line-height: 1; }
  .lines span { position: absolute; right: 0; left: 0; height: 0; border-top: 1px solid var(--line); }
  .lines b { position: absolute; top: -0.65rem; right: -34px; color: var(--muted); font-size: 0.8rem; font-weight: 400; line-height: 1.3rem; }
  .columns { position: absolute; top: 0; bottom: 0; right: 0; left: 0; display: flex; }
  .columns button { position: relative; flex: 1 1 0; min-width: 0; height: 100%; }
  .columns button:disabled { opacity: 1; }
  .columns i { position: absolute; bottom: 0; left: 50%; width: calc(100% - 2px); max-width: 24px; border-radius: 4px 4px 0 0; background: var(--one); transform: translateX(-50%); transition: height 0.25s ease-out, opacity 0.15s; }
  .month .columns i { max-width: 14px; border-radius: 3px 3px 0 0; }
  .columns .dim i { opacity: 0.38; }
  .columns button:hover i { opacity: 0.85; }
  .columns button:focus-visible { outline-offset: -2px; border-radius: 6px; }
  .tip { position: absolute; z-index: 1; margin-bottom: 8px; padding: 0.3rem 0.75rem; border-radius: 12px; background: var(--ink); color: var(--night); text-align: center; white-space: nowrap; line-height: 1.4; transform: translateX(50%); pointer-events: none; }
  .tip b, .tip small { display: block; }
  .tip small { font-size: 0.8rem; opacity: 0.8; }
  .labels { display: flex; margin-top: 0.35rem; margin-inline-start: 34px; color: var(--muted); font-size: 0.82rem; line-height: 1.5; }
  .labels span { flex: 1 1 0; min-width: 0; display: flex; justify-content: center; white-space: nowrap; }
  .labels .on { color: var(--ink); font-weight: 700; }

  dl { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 0.8rem; }
  dl div { padding: 0.9rem 1.1rem; border-radius: 20px; background: var(--card); }
  dt { color: var(--muted); font-size: 0.92rem; }
  dd { margin: 0; font-size: 1.12rem; font-weight: 700; line-height: 1.5; }
  dl small { color: var(--muted); font-size: 0.88rem; }

  .head { display: flex; align-items: center; justify-content: space-between; flex-wrap: wrap; gap: 0.6rem; min-height: 44px; margin-bottom: 0.7rem; }
  .tools { display: flex; flex-wrap: wrap; gap: 0.5rem; }
  .split { display: flex; gap: 2px; height: 10px; }
  .split i { flex: 1 1 0; min-width: 4px; border-radius: 5px; }
  i.film { background: var(--film); } i.series { background: var(--series); } i.other { background: var(--rest); }
  .kinds { display: flex; flex-wrap: wrap; gap: 0.3rem 1.3rem; margin: 0.6rem 0 0.9rem; padding: 0; list-style: none; color: var(--muted); }
  .kinds li { display: flex; align-items: center; gap: 0.45rem; }
  .kinds i { width: 12px; height: 12px; border-radius: 4px; }
  .kinds b { color: var(--ink); font-weight: 600; }
  ol { padding: 0; list-style: none; }
  .title { display: flex; align-items: center; gap: 0.9rem; width: 100%; padding: 0.5rem; margin-inline: -0.5rem; border-radius: 14px; text-align: start; }
  .title:disabled { opacity: 1; }
  .title:hover:not(:disabled) { background: var(--card-2); }
  .small { width: 44px; flex: none; }
  .small > :global(.poster) { border-radius: 9px; }
  .text { flex: 1; min-width: 0; }
  .text b { display: block; font-weight: 600; line-height: 1.5; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .share { display: block; height: 6px; margin-top: 0.3rem; border-radius: 3px; background: var(--card-2); overflow: hidden; }
  .title:hover:not(:disabled) .share { background: var(--line); }
  .share i { display: block; height: 100%; border-radius: 3px; background: var(--one); }
  .ms { flex: none; max-width: 42%; color: var(--muted); font-size: 0.95rem; text-align: left; }
  .none { padding: 0.8rem 0; color: var(--muted); }
  .ever { color: var(--muted); }
  .ever b { color: var(--ink); font-weight: 600; }
  @media (max-width: 760px) {
    .stats { padding-top: calc(var(--safe-top) + 0.7rem); padding-bottom: 1.5rem; gap: 0.9rem; }
    h1 { font-size: 1.5rem; }
    .choose { flex-direction: column; align-items: stretch; flex-wrap: nowrap; }
    .spans button { flex: 1; min-width: 0; }
    .when { justify-content: space-between; }
    .card { padding: 1.1rem 1rem; border-radius: 20px; }
    .sum b { font-size: 2.5rem; }
    .plot { height: 180px; }
    .labels { font-size: 0.76rem; }
    dl { grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 0.6rem; }
    dl div { padding: 0.75rem 0.9rem; }
    .ms { font-size: 0.88rem; }
  }
</style>
