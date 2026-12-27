"""Checks page.js in real Chrome: a player inside a cross-origin iframe, like most film sites."""
import json, pathlib, sys, threading, http.server, functools
from playwright.sync_api import sync_playwright

root = pathlib.Path(__file__).resolve().parents[2]
work = pathlib.Path(sys.argv[1]); work.mkdir(parents=True, exist_ok=True)
CH = '__np_test'
script = (root / 'src-tauri/page/page.js').read_text().replace('__NP_CHANNEL__', CH)

site = root / 'tests/site'

sys.path.insert(0, str(root / 'tests')); from files import Quiet
for port in (8931, 8932):
    s = http.server.ThreadingHTTPServer(('127.0.0.1', port), functools.partial(Quiet, directory=str(site)))
    threading.Thread(target=s.serve_forever, daemon=True).start()

fails = []
def check(name, ok, info=''):
    print(('ok   ' if ok else 'FAIL ') + name, info if not ok else '')
    if not ok: fails.append(name)

with sync_playwright() as p:
    b = p.chromium.launch(executable_path='/usr/bin/google-chrome', args=['--site-per-process', '--autoplay-policy=no-user-gesture-required'])
    pg = b.new_page(viewport={'width': 900, 'height': 600})
    errors = []; pg.on('pageerror', lambda e: errors.append(str(e)))
    pg.add_init_script(script)
    pg.goto('http://localhost:8931/index.html')
    pg.wait_for_timeout(2500)
    ask = lambda js: pg.evaluate(f'window[{json.dumps(CH)}].{js}')
    st = ask('status()')
    check('finds the video in the other-origin frame', st['video'] and st['video']['duration'] > 19000, st)
    check('finds the <track> and the downloaded .srt', sorted(t['count'] for t in st['tracks']) == [20, 20], st)
    check('knows both are English', all(t['lang'] == 'en' for t in st['tracks']), st)
    tr = ask(f"track({json.dumps(st['tracks'][0]['id'])})")
    check('returns the lines', bool(tr.get('cues') or tr.get('raw')))
    frame = pg.frames[1]
    check('page still gets its own data', frame.evaluate('window.got') > 100)
    names = ask('names()'); check('reports class names', 'ad-box' in names['classes'] and 'x' in names['ids'], names)

    font = sys.argv[2] if len(sys.argv) > 2 else None
    msg = {'cues': [{'start': 0, 'end': 20000, 'text': 'سڵاو، چۆنی؟\nئەمە تاقیکردنەوەیە'}], 'opts': {'size': 1}}
    if font:
        import base64; msg['font'] = base64.b64encode(open(font, 'rb').read()).decode()
    ask(f'show({json.dumps(msg)})'); pg.wait_for_timeout(700)
    box = frame.evaluate("""() => {const h=[...document.documentElement.children].find(e=>e.tagName==='DIV'); if(!h) return null; const r=h.getBoundingClientRect(); return {w:r.width,d:h.style.display}}""")
    # Lines change while the film plays, without sending everything again.
    ask("patch([[0, 'دێڕی گۆڕدراو']])"); pg.wait_for_timeout(300)
    check('draws over the video', box and box['d'] == 'flex' and box['w'] == 640, box)
    pg.screenshot(path=str(work / 'overlay.png'))

    frame.evaluate("document.addEventListener('click',()=>v.requestFullscreen(),{once:true})"); frame.click('#v'); pg.wait_for_timeout(900)
    n = frame.evaluate("[...v.textTracks].filter(t=>t.mode==='showing'&&t.language==='ckb').map(t=>t.cues.length)")
    check('uses a native track when the video itself is full screen', n == [1], n)
    pg.screenshot(path=str(work / 'full.png'))
    ask("patch([[0, 'لە پڕ شاشەدا']])"); pg.wait_for_timeout(300); t = frame.evaluate("[...v.textTracks].filter(t=>t.mode==='showing').map(t=>t.cues[0].text)"); check('also in full screen', len(t) == 1 and 'لە پڕ شاشەدا' in t[0], t)
    ask('exitFullscreen()'); frame.evaluate('document.exitFullscreen().catch(() => {})'); pg.wait_for_timeout(600)
    n = frame.evaluate("[...v.textTracks].filter(t=>t.mode==='showing').length"); check('and removes it afterwards', n == 0, n)

    frame.evaluate("document.addEventListener('click',()=>wrap.requestFullscreen(),{once:true})"); frame.click('#v'); pg.wait_for_timeout(700)
    check('moves into a full-screen player', frame.evaluate("[...wrap.children].length") == 2)
    frame.evaluate('document.exitFullscreen()'); pg.wait_for_timeout(300)

    pg.evaluate("document.querySelector('iframe').src='http://127.0.0.1:8932/player.html?ep=2'"); pg.wait_for_timeout(2500)
    ok = pg.frames[1].evaluate("[...document.documentElement.children].some(e=>e.tagName==='DIV'&&e.style.display==='flex')")
    check('keeps working after the player reloads', ok)
    ask('show({cues:[]})'); pg.wait_for_timeout(300)
    check('turns off cleanly', not pg.frames[1].evaluate("[...document.documentElement.children].some(e=>e.tagName==='DIV')"))
    check('reports how long it really played', 3000 < ask('status()')['played'] < 30000, ask('status()')['played'])

    # A film's page: what it is about, how long it played, and going on from where one stopped.
    pg.goto('http://localhost:8931/night-train-s1e2.html'); pg.wait_for_timeout(1500)
    a = ask('about()'); check('gathers what a page says about its film', a['heading'] == 'Night Train' and a['meta']['og:title'] == 'Night Train S01E02' and a['url'].endswith('s1e2.html'), a)
    st = ask('status()'); check('a new page starts from zero', st['played'] < 3000 and st['video']['duration'] > 300000, st)
    ask('resume(200000, 330000)'); pg.wait_for_timeout(2500); t = ask('status()')['video']['time']; check('goes on where the viewer stopped', 199000 < t < 206000, t)
    before = ask('status()')['played']; pg.frames[1].evaluate('v.currentTime = 300'); pg.wait_for_timeout(2500); gone = ask('status()')['played'] - before; check('a jump is not watching time', 500 < gone < 5500, gone)
    pg.frames[1].evaluate('v.pause()'); pg.wait_for_timeout(300); before = ask('status()')['played']; pg.wait_for_timeout(2500); check('nor is a pause', ask('status()')['played'] == before)
    ask('resume(100000, 999000)'); pg.wait_for_timeout(300); check('another video is left alone', ask('status()')['video']['time'] >= 300000)
    pg.evaluate("history.pushState({}, '', '/other?v=2'); document.title = 'Another film'"); a = ask('about()'); check('after a change without loading, old facts are left out', a['meta'] == {} and a['title'] == 'Another film', a)
    check('no page errors', not errors, errors)
    b.close()
sys.exit(bool(fails))
