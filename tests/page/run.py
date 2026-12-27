"""Checks page.js in real Chrome: a player inside a cross-origin iframe, like most film sites."""
import json, pathlib, subprocess, sys, threading, http.server, functools
from playwright.sync_api import sync_playwright

root = pathlib.Path(__file__).resolve().parents[2]
work = pathlib.Path(sys.argv[1]); work.mkdir(parents=True, exist_ok=True)
CH = '__np_test'
script = (root / 'src-tauri/page/page.js').read_text().replace('__NP_CHANNEL__', CH)

vid = work / 'v.webm'
if not vid.exists():
    subprocess.run(['ffmpeg', '-loglevel', 'error', '-y', '-f', 'lavfi', '-i', 'color=c=0x223344:s=640x360:d=20:r=10', '-c:v', 'libvpx', '-b:v', '100k', vid], check=True)
vtt = 'WEBVTT\n\n' + ''.join(f'00:{i:02}.000 --> 00:{i:02}.900\nEnglish line {i}\n\n' for i in range(20))
(work / 'a.vtt').write_text(vtt)
(work / 'film.en.srt').write_text(''.join(f'{i+1}\n00:00:{i:02},000 --> 00:00:{i:02},900\nLine {i}\n\n' for i in range(20)))
(work / 'player.html').write_text('''<!doctype html><meta http-equiv="Content-Security-Policy" content="style-src 'none'; require-trusted-types-for 'script'">
<body><div id=wrap><video id=v src=v.webm muted loop width=640 height=360><track kind=subtitles srclang=en label=English src=a.vtt></video></div>
<script>fetch('film.en.srt').then(r=>r.text()).then(t=>window.got=t.length);v.play()</script>''')
(work / 'index.html').write_text('<!doctype html><h1>site</h1><div class="ad-box banner" id=x></div><iframe src="http://127.0.0.1:8932/player.html" width=700 height=420 allowfullscreen></iframe>')

class Quiet(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *a): pass
for port in (8931, 8932):
    s = http.server.ThreadingHTTPServer(('127.0.0.1', port), functools.partial(Quiet, directory=str(work)))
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
    check('draws over the video', box and box['d'] == 'flex' and box['w'] == 640, box)
    pg.screenshot(path=str(work / 'overlay.png'))

    frame.evaluate("document.addEventListener('click',()=>v.requestFullscreen(),{once:true})"); frame.click('#v'); pg.wait_for_timeout(900)
    n = frame.evaluate("[...v.textTracks].filter(t=>t.mode==='showing'&&t.language==='ckb').map(t=>t.cues.length)")
    check('uses a native track when the video itself is full screen', n == [1], n)
    pg.screenshot(path=str(work / 'full.png'))
    ask('exitFullscreen()'); frame.evaluate('document.exitFullscreen()'); pg.wait_for_timeout(600)
    n = frame.evaluate("[...v.textTracks].filter(t=>t.mode==='showing').length"); check('and removes it afterwards', n == 0, n)

    frame.evaluate("document.addEventListener('click',()=>wrap.requestFullscreen(),{once:true})"); frame.click('#v'); pg.wait_for_timeout(700)
    check('moves into a full-screen player', frame.evaluate("[...wrap.children].length") == 2)
    frame.evaluate('document.exitFullscreen()'); pg.wait_for_timeout(300)

    pg.evaluate("document.querySelector('iframe').src='http://127.0.0.1:8932/player.html?ep=2'"); pg.wait_for_timeout(2500)
    ok = pg.frames[1].evaluate("[...document.documentElement.children].some(e=>e.tagName==='DIV'&&e.style.display==='flex')")
    check('keeps working after the player reloads', ok)
    ask('show({cues:[]})'); pg.wait_for_timeout(300)
    check('turns off cleanly', not pg.frames[1].evaluate("[...document.documentElement.children].some(e=>e.tagName==='DIV')"))
    check('no page errors', not errors, errors)
    b.close()
sys.exit(bool(fails))
