"""Drives the finished app on Windows or Android through the web views' debugging port.

Run by .github/workflows/try.yml, which starts the app first. It checks what only
the real thing can show: ads blocked inside frames, subtitles drawn over a player,
pop-ups stopped, full screen, and that web pages cannot reach the app.

    python tests/device.py windows|android
"""
import base64, functools, hashlib, http.server, io, json, os, pathlib, re, subprocess, sys, threading, time, urllib.request
import websocket

system = sys.argv[1]
site = pathlib.Path(__file__).parent / 'site'
DEBUG = 'http://127.0.0.1:9222'
# The public lists switch hiding off on localhost, for web developers, so ad pages
# use another name for this machine. try.yml adds it to the Windows hosts file.
ADS = 'http://np.test:8932' if system == 'windows' else 'http://10.0.2.2:8932'

# ----------------------------------------------------------------- test servers
from files import Quiet
class Model(http.server.BaseHTTPRequestHandler):
    def log_message(self, *a): pass
    def do_POST(self):
        ask = [l.split('|', 1) for l in json.loads(self.rfile.read(int(self.headers['content-length'])))['messages'][1]['content'].split('Translate:\n')[-1].splitlines()]
        lines = '\n'.join(f'{i}|دێڕی كوردی {t}' for i, t in ask)
        out = json.dumps({'choices': [{'message': {'content': lines}}]}).encode()
        self.send_response(200); self.send_header('content-type', 'application/json'); self.end_headers(); self.wfile.write(out)
for port, h in ((8931, functools.partial(Quiet, directory=str(site))), (8932, functools.partial(Quiet, directory=str(site))), (9100, Model)):
    threading.Thread(target=http.server.ThreadingHTTPServer(('0.0.0.0', port), h).serve_forever, daemon=True).start()

# --------------------------------------------------------------- debugging port
# Old web engines do not know `?.` and other newer things used in this file, so
# they get what the interface's build tools make of it.
old_engine, converter = False, None
def plainer(code):
    global converter
    if not converter:
        tools = (site.parents[1] / 'ui/node_modules/rolldown/dist/utils-index.mjs').resolve().as_uri()
        converter = subprocess.Popen(['node', '--input-type=module', '-e', f'''import {{transformSync}} from '{tools}'; import {{createInterface}} from 'readline';
            for await (const l of createInterface({{input: process.stdin}})) console.log(JSON.stringify(transformSync('a.js', JSON.parse(l), {{target: 'chrome70', sourceType: 'script'}}).code))'''],
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, encoding='utf-8')
    converter.stdin.write(json.dumps(code) + '\n'); converter.stdin.flush()
    return json.loads(converter.stdout.readline())
class Page:
    def __init__(self, t):
        self.info, self.n = t, 0
        self.ws = websocket.create_connection(t['webSocketDebuggerUrl'].replace('localhost', '127.0.0.1'), timeout=40, suppress_origin=True)
    def send(self, method, **params):
        self.n += 1; mine = self.n
        self.ws.send(json.dumps({'id': mine, 'method': method, 'params': params}))
        while True:
            m = json.loads(self.ws.recv())
            if m.get('id') == mine:
                if 'error' in m: raise RuntimeError(m['error'])
                return m['result']
    def js(self, code, context=None):
        extra = {'contextId': context} if context else {}
        r = self.send('Runtime.evaluate', expression=plainer(code) if old_engine else code, awaitPromise=True, returnByValue=True, userGesture=True, **extra)
        if 'exceptionDetails' in r: raise RuntimeError(json.dumps(r['exceptionDetails'])[:400])
        return r['result'].get('value')

def targets():
    return json.load(urllib.request.urlopen(DEBUG + '/json', timeout=10))
def wait(what, seconds=30, step=0.5):
    end = time.time() + seconds; last = None
    while time.time() < end:
        try:
            last = what()
            if last: return last
        except Exception as e: last = None; err = e
        time.sleep(step)
    return last
def page(match, seconds=20):
    t = wait(lambda: next((t for t in targets() if t['type'] in ('page', 'iframe') and match in t['url']), None), seconds)
    if not t: raise RuntimeError(f'no page {match!r}; open: ' + str(wait(lambda: [(t['type'], t['url'][:60]) for t in targets()], 1)))
    return Page(t)
def in_frame(match, code):
    """Other-site frames are separate targets on Windows, and part of the page on Android."""
    if any(t['type'] == 'iframe' and match in t['url'] for t in targets()): return page(match).js(code)
    top = page('8931'); top.send('Page.enable')
    def find(n):
        if match in n['frame']['url']: return n['frame']['id']
        return next((f for c in n.get('childFrames', []) if (f := find(c))), None)
    world = top.send('Page.createIsolatedWorld', frameId=find(top.send('Page.getFrameTree')['frameTree']), worldName='test')
    return top.js(code, world['executionContextId'])

def adb(*what): return subprocess.run(['adb', *what], capture_output=True, text=True).stdout
def seen():
    """What Android itself shows: texts with their places."""
    adb('shell', 'uiautomator', 'dump', '/sdcard/w.xml'); out = []
    for n in re.findall(r'<node [^>]*>', adb('shell', 'cat', '/sdcard/w.xml')):
        text = re.search(r' text="([^"]*)"', n)[1] or re.search(r' content-desc="([^"]*)"', n)[1]
        if text: x, y, x2, y2 = map(int, re.search(r'bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"', n).groups()); out.append((text, (x + x2) // 2, (y + y2) // 2))
    return out
def tap(*words, seconds=25):
    """Presses the first of these buttons that Android shows. Returns which."""
    def find():
        there = seen()
        return next(((w, x, y) for w in words for t, x, y in there if t.lower() == w.lower() or (w.endswith('…') and t.startswith(w[:-1]))), None)
    at = wait(find, seconds, 1)
    if at: adb('shell', 'input', 'tap', str(at[1]), str(at[2])); time.sleep(1.5)
    return at and at[0]

def picture(name):
    from PIL import Image
    if system == 'windows':
        from PIL import ImageGrab; im = ImageGrab.grab()
    else:
        im = Image.open(io.BytesIO(subprocess.run(['adb', 'exec-out', 'screencap', '-p'], capture_output=True).stdout))
    im = im.convert('RGB'); im.thumbnail((900, 900)); b = io.BytesIO(); im.save(b, 'JPEG', quality=60)
    print(f'PICTURE {name} ' + base64.b64encode(b.getvalue()).decode(), flush=True)

fails = []
def check(name, ok, info=''):
    print(('ok   ' if ok else 'FAIL ') + name, '' if ok else str(info)[:400], flush=True)
    if not ok: fails.append(name)

# ------------------------------------------------------------------------ tests
app = None
call = lambda cmd, args='{}': app.js(f"window.__TAURI_INTERNALS__.invoke({json.dumps(cmd)},{args}).then(r=>({{ok:r===undefined?null:r}}),e=>({{err:e}}))")
def go(url):
    app.js("document.querySelector('.browser header .icon-btn')?.click()"); time.sleep(0.8)
    app.js(f"""(async()=>{{const i=document.querySelector('form[role=search] input');i.value={json.dumps(url)};i.dispatchEvent(new Event('input',{{bubbles:true}}));
        await new Promise(r=>setTimeout(r,80));document.querySelector('form[role=search] [type=submit],form[role=search] .btn').click()}})()""")
def tests():
    global app, old_engine
    app = page('tauri.localhost', 60); old_engine = int(re.search(r'Chrome/(\d+)', app.js('navigator.userAgent'))[1]) < 95
    check('interface loads', wait(lambda: app.js("document.querySelectorAll('.home .tile, .home article').length > 0")))
    print('     engine:', app.js('navigator.userAgent')); print('     window:', app.js('[innerWidth,innerHeight,devicePixelRatio].join(" x ")'), '| bars:', app.js("getComputedStyle(document.documentElement).getPropertyValue('--safe-top')"))
    info = call('app_info'); check('commands answer', info.get('ok', {}).get('platform') == system, info); print('     info:', info)
    fresh = call('sites_list', '{"fresh":true}'); check('the list of sites loads online', fresh.get('ok') and len(fresh['ok']['sections']) > 0, fresh)
    words = [w for g in (fresh.get('ok') or {}).get('sections', []) for s in g['sites'] for w in (g['title'], s['title'], s.get('about', ''))]
    missing = lambda: [w for w in words if w not in app.js("document.querySelector('.home').textContent")]
    check('and is what the home screen shows', wait(lambda: not missing(), 8), missing()); print('     sites in the list:', len(words) // 3)
    check('Rabar_021 is used', app.js("document.fonts.load('16px Rabar_021','ئەڵڕ').then(f=>f.length>0)"))
    picture('home')
    # Without a key the panel must ask for one, and Google's answer about a wrong one must be shown.
    go('http://localhost:8931/index.html'); wait(lambda: (call('browser_status').get('ok') or {}).get('tracks'), 25)
    if not (fresh.get('ok') or {}).get('translator'):
        app.js("document.querySelector('.cc').click()"); check('a missing key is asked for', wait(lambda: app.js("!!document.querySelector('.setup')"), 8)); picture('nokey')
        app.js("(async()=>{const i=document.querySelector('.setup input');i.value='not-a-real-key';i.dispatchEvent(new Event('input',{bubbles:true}));await new Promise(r=>setTimeout(r,100));document.querySelector('.setup').requestSubmit()})()")
        said = wait(lambda: app.js("document.querySelector('.error')?.innerText"), 40); check('a wrong key is explained', said and 'API key' in said, said or app.js("document.querySelector('.count')?.innerText")); picture('wrongkey')
    app.js("document.querySelector('.browser header .icon-btn').click()"); time.sleep(1)
    s = call('settings_get')['ok']; s |= {'geminiKey': '', 'engine': 'compatible', 'baseUrl': 'http://127.0.0.1:9100/v1', 'model': 'test', 'recent': []}
    check('settings are stored', 'err' not in call('settings_set', json.dumps({'settings': s})) and call('settings_get')['ok']['model'] == 'test')
    app.js('location.reload()'); time.sleep(3); wait(lambda: app.js("!!document.querySelector('.home')"))
    ready = wait(lambda: call('shield_status')['ok']['rulesReady'], 90); check('full filter lists download', ready, call('shield_status'))

    go('http://localhost:8931/evil.html'); evil = page('evil.html')
    title = wait(lambda: (t := evil.js('document.title')).startswith('result:') and t, 10); check('a web page cannot call the app', title and 'LEAK' not in title, title); print('     page saw:', title)

    go(ADS + '/ads.html'); ads = page('ads.html'); wait(lambda: ads.js("window.frameAd && ad!=='pending'"), 15)
    check('ads are blocked on the page', ads.js('ad') == 'blocked', ads.js('ad')); check('and inside frames from other sites', ads.js('window.frameAd') == 'blocked', ads.js('window.frameAd'))
    check('blocked pictures leave no broken icon', ads.js("document.getElementById('adimg').naturalWidth") == 1)
    check('empty ad boxes are hidden', wait(lambda: ads.js("getComputedStyle(document.getElementById('div-gpt-ad-1')).display==='none'"), 8)); n = call('shield_status')['ok']['blocked']; check('blocked ads are counted', n >= 2, n)
    ads.js("void window.open('https://pop.example.org/win')")
    check('pop-ups are stopped and reported', wait(lambda: app.js("document.querySelector('.strip')?.innerText.includes('pop.example.org')"), 6), app.js("document.querySelector('.strip')?.innerText")); check('no extra window stays open', wait(lambda: not any('pop.example.org' in t['url'] for t in targets()), 6))

    go('http://localhost:8931/index.html')
    st = wait(lambda: (x := call('browser_status').get('ok')) and x['tracks'] and x['video'] and x['video']['time'] > 0 and x, 25); check('video plays and its subtitles are found', st, call('browser_status'))
    overlay = "(()=>{const h=[...document.documentElement.children].find(e=>e.tagName==='DIV');return !!h&&h.style.display==='flex'})()"
    check('Kurdish is drawn over the player without a click', wait(lambda: in_frame('player.html', overlay), 25)); picture('watching')
    app.js("document.querySelector('.cc').click()"); time.sleep(1.5); check('every line is translated', app.js("document.querySelector('.bar').ariaValueNow ?? document.querySelector('.bar').getAttribute('aria-valuenow')") == '100', app.js("document.querySelector('.count')?.innerText"))
    a = app.js("(r=>({x:r.x,y:r.y,w:r.width,h:r.height}))(document.querySelector('.area').getBoundingClientRect())"); w = wait(lambda: abs((v := page('index.html').js('document.documentElement.clientWidth')) - a['w']) < 20 and v, 6); check('the page fits the space left for it', w, (a, page('index.html').js('innerWidth'))); picture('panel')
    app.js("[...document.querySelectorAll('aside .btn')].at(-1).click()"); time.sleep(1.5); toast = app.js("document.querySelector('.toast')?.innerText"); check('the subtitle file is saved', toast and '.srt' in toast, toast)

    in_frame('player.html', 'document.getElementById("v").requestFullscreen()'); time.sleep(3)
    top = page('index.html'); size = top.js('[innerWidth,innerHeight,screen.width,screen.height]'); full = in_frame('player.html', "[...document.getElementById('v').textTracks].some(t=>t.mode==='showing'&&t.language==='ckb')")
    check('a full-screen video fills the screen', system == 'android' or (size[0] >= size[2] - 2 and size[1] >= size[3] - 2), size); check('and keeps its Kurdish subtitles', full); picture('fullscreen')
    in_frame('player.html', 'document.exitFullscreen()'); check('and returns to its place', wait(lambda: abs(page('index.html').js('document.documentElement.clientWidth') - a['w']) < 20, 8), page('index.html').js('innerWidth'))

    if system == 'android':
        pid = lambda: subprocess.run(['adb', 'shell', 'pidof', 'com.notplayer.app'], capture_output=True, text=True).stdout.strip()
        front = lambda: 'com.notplayer.app' in subprocess.run(['adb', 'shell', 'dumpsys activity activities | grep -E "topResumedActivity|mResumedActivity"'], capture_output=True, text=True).stdout
        subprocess.run(['adb', 'shell', 'input', 'keyevent', '4']); home = wait(lambda: app.js("!!document.querySelector('.home')"), 10); time.sleep(1.5)
        check('the back button leads home', home and front(), (home, front()))
        bar = app.js("[document.querySelector('nav').getBoundingClientRect().bottom, innerHeight, getComputedStyle(document.documentElement).getPropertyValue('--safe-bottom')]"); check("the menu stays above the phone's buttons", bar[1] - bar[0] >= 20, bar); picture('home-again')
        app.js("document.querySelector('nav button:nth-child(5)').click()"); time.sleep(0.6); subprocess.run(['adb', 'shell', 'input', 'keyevent', '4']); time.sleep(1.5)
        check('and home from the settings', app.js("!!document.querySelector('.home')"))
        subprocess.run(['adb', 'shell', 'input', 'keyevent', '4']); time.sleep(3)
        was = pid(); check('back at home leaves the app without closing it', was and not front(), (was, front()))
        subprocess.run(['adb', 'shell', 'am', 'start', '-W', '-n', 'com.notplayer.app/.MainActivity'], capture_output=True); time.sleep(2)
        check('and it is still there afterwards', pid() == was and app.js("!!document.querySelector('.home')"), (was, pid()))
    else: app.js("document.querySelector('.browser header .icon-btn').click()"); time.sleep(1)
    check('leaving stops the page', not any('8931' in t['url'] or '8932' in t['url'] for t in targets()), [t['url'] for t in targets()])
    go(ADS + '/ads.html'); check('and it can be opened again', wait(lambda: page('ads.html').js('document.title') == 'ads', 10))
    # Lists: a film that plays is remembered with name, episode, picture and place, and can be found by searching.
    app.js("document.querySelector('.browser header .icon-btn')?.click()"); time.sleep(1.5); already = call('library_get')['ok']['milliseconds']; s = call('settings_get')['ok']; call('settings_set', json.dumps({'settings': s | {'bookmarks': [{'title': 'Site', 'url': 'http://localhost:8931/'}]}})); app.js('location.reload()'); time.sleep(3); wait(lambda: app.js("!!document.querySelector('.home')")); js = lambda c: app.js(c)
    go('http://localhost:8931/night-train-s1e2.html'); began = time.time()
    check('a film page gets its two buttons', wait(lambda: js("[...document.querySelectorAll('.mark')].filter(b=>b.offsetParent).length") == 2, 25))
    js("void [...document.querySelectorAll('.mark')].filter(b=>b.offsetParent)[1].click()"); lib = lambda: call('library_get')['ok']
    kept = wait(lambda: any(e['played'] for e in lib()['entries']), 45); time.sleep(4); js("void document.querySelector('.browser header .icon-btn').click()"); time.sleep(1.5); l = lib(); e = l['entries'][0] if l['entries'] else {}
    check('the episode is remembered', kept and (e['name'], e.get('season'), e.get('episode'), e['series']) == ('Night Train', 1, 2, True) and e['later'] and e['image'].endswith('/poster.png'), l)
    gone = (time.time() - began) * 1000; ran = l['milliseconds'] - already; check('and how long it was watched', 15000 <= ran <= gone, (ran, gone)); print('     watched:', ran, 'ms of', round(gone), 'at', e.get('position'))
    check('it is on top of the home screen, with its picture', wait(lambda: 'Night Train' in (js("document.querySelector('.last')?.innerText") or '') and js("!!document.querySelector('.last .poster img')"), 15), js("document.querySelector('.last')?.innerText")); picture('last')
    # A site that is empty without its scripts and hides its search box: the app has to use it like a person.
    ask = lambda: call('search_site', json.dumps({'url': ADS + '/spa.html', 'hint': '', 'words': 'night train', 'turn': int(time.time() * 1000)})).get('ok') or {}
    began = time.time(); a = ask(); check('a scripted site is searched by typing', [f['name'] for f in a.get('found', [])] == ['Night Train'] and a['found'][0]['image'].endswith('/poster.png') and a['page'].endswith('?name=night%20train'), a); print('     took', round(time.time() - began, 1), 's')
    began = time.time(); a = ask(); check('also when the address it learned does not work', len(a.get('found', [])) == 1, a); print('     took', round(time.time() - began, 1), 's')
    # Only the test site may really be searched from here, not everyone's websites. Android has no way to arrange that.
    if system == 'windows':
        js("""void (()=>{const real=window.fetch;window.asked=0;window.fetch=(u,o)=>String(u).includes('search_site')&&!String(o?.body).includes('localhost:8931')?(window.asked++,Promise.resolve(new Response('{"page":"","found":[]}',{headers:{'Tauri-Response':'ok','content-type':'application/json'}}))):real(u,o)})()""")
        go('night train'); found = wait(lambda: js("[...document.querySelectorAll('.search section')].find(s=>s.querySelector('h2').textContent==='Site')?.querySelectorAll('.film').length"), 40); check('one search looks into the sites of the list', found == 1, (found, js("document.querySelector('.search')?.innerText")))
        wait(lambda: js("!document.querySelector('.search progress')"), 60); check('and into all of them', js('window.asked') > 3, js('window.asked')); print('     search:', js("document.querySelector('.search .state')?.innerText"), '| with results:', js("[...document.querySelectorAll('.search .head h2')].map(h=>h.textContent).join(', ')")); picture('search')
        js("void document.querySelector('.search header .icon-btn').click()")
    time.sleep(0.7); js("void document.querySelector('.last').click()"); at = e.get('position', 0)
    on = wait(lambda: (v := (call('browser_status').get('ok') or {}).get('video')) and v['time'] >= at - 1000 and v, 25); check('and it goes on where it stopped', on and at > 9000, (at, call('browser_status')))
    js("void document.querySelector('.browser header .icon-btn').click()"); time.sleep(1); js("void document.querySelector('nav button:nth-child(2)').click()"); time.sleep(1.5); check('and it waits in the list', 'Night Train' in js("document.querySelector('.films').innerText")); picture('list')
    js("void document.querySelector('.list .time').click()"); time.sleep(1.5)
    check('and in the diagram of the week', wait(lambda: 'Night Train' in js("document.querySelector('.stats ol').innerText"), 6) and js("[...document.querySelectorAll('.columns button i')].some(i=>i.offsetHeight>5)"), js("document.querySelector('.stats').innerText")); picture('stats')
    if system == 'android':
        photo()
    if info['ok']['offline']: check('offline translation is in this build', call('offline_status')['ok']['available'])
def photo():
    """What the profile picture needs: Android's own picker, and a photo from it that the page can read."""
    global app
    app = page('tauri.localhost', 60); js = lambda c: app.js(c)
    from PIL import Image
    Image.new('RGB', (900, 1200), '#cc2222').save('/tmp/face-test.jpg'); adb('push', '/tmp/face-test.jpg', '/sdcard/Download/face-test.jpg'); adb('shell', 'am', 'broadcast', '-a', 'android.intent.action.MEDIA_SCANNER_SCAN_FILE', '-d', 'file:///sdcard/Download/face-test.jpg'); time.sleep(2)
    js("void (()=>{const i=document.createElement('input');i.type='file';i.accept='image/*';i.onchange=async()=>{const f=i.files[0];window.faceFile=f?[f.name,f.type,f.size].join(' '):'no file';try{let b;for(let n=0;!b;n++){try{b=await new Response(f).arrayBuffer()}catch(e){if(n>2)throw e;window.faceFile+=' again';await new Promise(r=>setTimeout(r,500))}}const m=new Image();m.src=URL.createObjectURL(new Blob([b]));await m.decode();window.gotFace=m.naturalWidth+'x'+m.naturalHeight}catch(e){window.faceFile+=' '+e;const say=(n,p)=>p.then(r=>window.faceFile+=' | '+n+' ok '+(r.byteLength||r.width||r),e=>window.faceFile+=' | '+n+' '+e);window.faceFile+=' | '+f.lastModified;await say('buffer',new Response(f).arrayBuffer());await say('reader',new Promise((a,b)=>{const r=new FileReader();r.onload=()=>a(r.result.length);r.onerror=()=>b(r.error);r.readAsDataURL(f)}));await say('bitmap',createImageBitmap(f));await new Promise(r=>setTimeout(r,2500));await say('later',new Response(f).arrayBuffer())}};window.faceInput=i;i.click()})()"); time.sleep(4); picture('picker')
    for _ in range(3):
        if js("window.gotFace"): break
        if not tap('face-test.jpg…', 'Photo taken…', seconds=6): tap('Show roots', seconds=4); tap('Downloads', seconds=6)
        elif (left := next((t for t in seen() if t[0].startswith('face-test.jpg')), None)): adb('shell', 'input', 'tap', str(left[1]), str(left[2] - 150)); time.sleep(2)  # The name lies below the picture.
    time.sleep(5); check('a photo can be picked', wait(lambda: js("window.gotFace") == '900x1200', 8), js("JSON.stringify([window.gotFace, window.faceFile, !!window.faceInput, window.faceInput&&faceInput.files.length])"))
def real_sites():
    """Opens real pages and reports pictures and icon fonts that did not load."""
    global app
    app = page('tauri.localhost', 60); wait(lambda: call('shield_status')['ok']['rulesReady'], 90); time.sleep(6); picture('home')
    # The list the app itself uses, or the addresses in the SITES variable.
    chosen = os.environ.get('SITES', '').split() or [s['url'] for g in json.loads((site.parents[1] / 'tests/sites.json').read_text('utf-8'))['sections'] for s in g['sites']]
    for url in dict.fromkeys(chosen):
        name = re.sub(r'\W+', '-', url.split('/', 2)[2].removeprefix('www.'))[:28].strip('-')
        try:
            go(url); time.sleep(11)
            seen = page(url.split('/')[2].removeprefix('www.'), 5)
            r = seen.js("""(()=>{const im=[...document.images];return {title:document.title.slice(0,60),images:im.length,
              broken:im.filter(i=>i.complete&&!i.naturalWidth&&i.currentSrc).map(i=>i.currentSrc.slice(0,140)).slice(0,6),
              fonts:[...document.fonts].filter(f=>f.status==='error').map(f=>f.family).slice(0,5),video:document.querySelectorAll('video').length,frames:document.querySelectorAll('iframe').length,live:[...new Set([...document.links].map(a=>a.href).filter(h=>/live|stream|direct|بث/i.test(decodeURI(h))))].slice(0,5),text:document.body.innerText.length}})()""")
            print('SITE', name, json.dumps(r, ensure_ascii=False), '| blocked:', call('shield_status')['ok']['blocked'], flush=True); picture('site-' + name)
        except Exception as e: print('SITE', name, 'did not open:', str(e)[:200], flush=True)
def real_search():
    """How the search does on some well-known sites, with a word that any of them should know."""
    global app
    app = page('tauri.localhost', 60); wait(lambda: app.js("!!document.querySelector('.home')"), 60)
    for s in (s for g in json.loads((site.parents[1] / 'tests/sites.json').read_text('utf-8'))['sections'] for s in g['sites']):
        for words in os.environ.get('SITES', '').split() or ('love', 'ئەوین'):
            began = time.time(); a = call('search_site', json.dumps({'url': s['url'], 'hint': s.get('search', ''), 'words': words, 'turn': int(time.time() * 1000)})).get('ok') or {}
            print('SEARCH', s['url'].split('/')[2], '|', words, '|', round(time.time() - began, 1), 's |', len(a.get('found', [])), 'found |', a.get('page'), '|', [(f['name'][:40], bool(f['image'])) for f in a.get('found', [])[:3]], flush=True)
def probe():
    """What the search has to work with on a page. For finding out why it fails somewhere."""
    global app
    app = page('tauri.localhost', 60); wait(lambda: call('shield_status')['ok']['rulesReady'], 90)
    for url in os.environ.get('SITES', '').split():
        try:
            go(url); time.sleep(9); p = page(url.split('/')[2].removeprefix('www.'), 8)
            print('PROBE', url, json.dumps(p.js(r"""(()=>{const all=[];const walk=(r)=>{for(const e of r.querySelectorAll('*')){all.push(e);if(e.shadowRoot)walk(e.shadowRoot)}};walk(document);
              const S=/search|query|keyword|find|گەڕان|بگەڕ|بحث/i, cut=(e)=>e.cloneNode(false).outerHTML.slice(0,230), at=(e)=>[e.type,e.name,e.id,e.placeholder,e.title,e.getAttribute('aria-label'),e.getAttribute('class'),e.getAttribute('href')].join(' ');
              return {url:location.href,title:document.title.slice(0,60),nodes:all.length,shadow:all.filter(e=>e.shadowRoot).length,frames:document.querySelectorAll('iframe').length,links:all.filter(e=>e.matches('a[href]')).length,
                inputs:all.filter(e=>e.matches('input,textarea,[contenteditable]')).slice(0,6).map(cut), search:all.filter(e=>!e.matches('input,path,style,script,meta,link')&&S.test(at(e))).slice(0,9).map(cut),
                hits:all.filter(e=>e.matches('a[href]')&&/love/i.test(e.textContent+e.href)).slice(0,2).map(e=>e.outerHTML.replace(/<svg.*?<\/svg>/gs,'').slice(0,900)), words:document.body.innerText.replace(/\s+/g,' ').slice(0,260)}})()"""), ensure_ascii=False), flush=True)
            reader = (site.parents[1] / 'crates/core/src/reader.js').read_text('utf-8'); do = lambda c: p.js('(()=>{' + reader + '\nreturn window[CH].' + c + '})()')
            for n in range(3):
                step = do("ask('love')"); time.sleep(3.5); print('  STEP', n, step, json.dumps(do("look('love')")), json.dumps(p.js("[...document.querySelectorAll('input')].filter(e=>!/checkbox|radio|hidden/.test(e.type)).slice(0,4).map(e=>e.outerHTML.slice(0,200)+' = '+e.value)"), ensure_ascii=False), flush=True)
                if step == 'typed': break
            print('  CARDS', json.dumps(p.js(r"""[...document.querySelectorAll('a[href]')].filter(a=>/love/i.test(a.textContent+a.href)&&!/popular_search/.test(a.outerHTML)).slice(0,2).map(a=>{let c=a;for(let i=0;i<4&&!c.querySelector('img');i++)c=c.parentElement;return c.outerHTML.replace(/<svg.*?<\/svg>/gs,'').replace(/class="[^"]*"/g,'').slice(0,1300)})"""), ensure_ascii=False), flush=True)
        except Exception as e: print('PROBE', url, 'failed', str(e)[:200], flush=True)
def start():
    """Whether the interface appears at all, and what the web engine has against it if not."""
    global app
    app = page('tauri.localhost', 60); print('     engine:', app.js('navigator.userAgent'))
    app.send('Runtime.enable'); app.send('Log.enable'); app.send('Page.enable'); app.send('Page.reload'); end = time.time() + 10; app.ws.settimeout(2)
    while time.time() < end:
        try: m = json.loads(app.ws.recv())
        except Exception: continue
        if m.get('method') in ('Runtime.exceptionThrown', 'Log.entryAdded') or (m.get('method') == 'Runtime.consoleAPICalled' and m['params']['type'] in ('error', 'warning')): print('     says:', json.dumps(m['params'])[:700])
    app.ws.settimeout(40); check('the interface appears', app.js("!!document.querySelector('.home form')"), app.js("document.body.innerHTML.slice(0,300)")); picture('start')
def shared():
    """A new user without any key: the server named in the live list has to translate."""
    global app
    app = page('tauri.localhost', 60); print('     version:', call('app_info')['ok']['version'])
    check('no key is set', not call('settings_get')['ok'].get('geminiKey'))
    at = wait(lambda: call('sites_list', '{"fresh":true}')['ok'].get('translator'), 330, 10); check('the live list names a server', at, at)
    app.js('location.reload()'); time.sleep(3); wait(lambda: app.js("!!document.querySelector('.home')")); time.sleep(4)  # As when it is started again.
    go('http://localhost:8931/index.html'); began = time.time()
    drawn = "(()=>{const h=[...document.documentElement.children].find(e=>e.tagName==='DIV');return !!h&&h.style.display==='flex'&&(h.innerText||h.shadowRoot?.textContent||'yes')})()"
    seen = wait(lambda: in_frame('player.html', drawn), 60, 0.2); check('Kurdish is drawn over the player', seen, app.js("document.querySelector('.error')?.innerText")); print('     after opening the page:', round(time.time() - began, 1), 's |', seen)
    app.js("document.querySelector('.cc').click()"); time.sleep(3)
    check('every line is translated', app.js("document.querySelector('.bar')?.getAttribute('aria-valuenow')") == '100', app.js("document.querySelector('.count')?.innerText")); check('nobody is asked for a key', not app.js("!!document.querySelector('.setup')"))
    print('     panel:', app.js("document.querySelector('aside')?.innerText")); picture('shared')
def update_on_phone():
    """Finds a newer version, installs it from inside the app, and opens it. try.yml builds both."""
    global app
    new = pathlib.Path('new.apk').read_bytes(); (site / 'NOTPlayer.apk').write_bytes(new)
    (site / 'latest.json').write_text(json.dumps({'tag_name': 'v9.0.0', 'body': 'Newer', 'assets': [{'name': 'NOTPlayer.apk', 'size': len(new), 'digest': 'sha256:' + hashlib.sha256(new).hexdigest(), 'browser_download_url': 'http://127.0.0.1:8931/NOTPlayer.apk'}]}))
    app = page('tauri.localhost', 60); before = call('app_info')['ok']['version']; s = call('settings_get')['ok']; call('settings_set', json.dumps({'settings': s | {'theme': 'light'}}))
    app.js('location.reload()'); time.sleep(3)
    shown = wait(lambda: app.js("(document.querySelector('.home aside')||{}).innerText"), 30); check('the new version is offered on the phone', shown and '9.0.0' in shown, shown); picture('offered')
    check('at the top of the screen', app.js("document.querySelector('.home aside').getBoundingClientRect().bottom < innerHeight / 3"))
    app.js("document.querySelector('.home aside .main').click()"); time.sleep(3); picture('downloaded')
    said = tap('Settings', 'Update', 'Install', seconds=60); check('Android asks', said, seen()); picture('asked')
    if said == 'Settings':
        # Once per phone: the app has to be allowed to install.
        check('the app can be allowed', tap('Allow from this source'), seen()); picture('allowed')
        # Newer versions of Android go on by themselves, older ones after going back.
        on = tap('Update', 'Install', seconds=8)
        if not on: adb('shell', 'input', 'keyevent', '4'); time.sleep(2); on = tap('Update', 'Install', seconds=40)
        check('and then it goes on', on, seen())
    has = lambda: '9.0.0' in adb('shell', 'dumpsys', 'package', 'com.notplayer.app').split('versionName=')[1][:12]
    check('the new version is installed over the old one', wait(has, 60, 2), seen()); picture('installed')
    adb('shell', 'am', 'start', '-W', '-n', 'com.notplayer.app/.MainActivity'); time.sleep(8); adb('forward', 'tcp:9222', 'localabstract:webview_devtools_remote_' + adb('shell', 'pidof', 'com.notplayer.app').strip())
    app = page('tauri.localhost', 60); wait(lambda: app.js("!!document.querySelector('.home')")); after = call('app_info')['ok']['version']; check('it opens', after == '9.0.0', after); print('     version:', before, '->', after)
    check('with everything still there', call('settings_get')['ok']['theme'] == 'light'); check('and offers nothing more', not app.js("!!document.querySelector('.home aside')")); picture('updated')
def update():
    """Presses the update button and waits for the new version to open by itself."""
    if system == 'android': return update_on_phone()
    global app
    app = page('tauri.localhost', 60); before = call('app_info')['ok']['version']
    shown = wait(lambda: app.js("document.querySelector('.home aside')?.innerText"), 30); check('the new version is offered', shown, shown); picture('offered')
    app.js("document.querySelector('.home aside .main').click()"); time.sleep(3)
    follow(before)
def replace():
    """Runs a newer installer over the open app, the way the app itself does after a download."""
    global app
    app = page('tauri.localhost', 60); before = call('app_info')['ok']['version']
    s = call('settings_get')['ok']; call('settings_set', json.dumps({'settings': s | {'theme': 'light'}}))
    subprocess.Popen([str(next(pathlib.Path('setup').glob('*.exe')).resolve()), '/P', '/R', '/UPDATE']); subprocess.run(['taskkill', '/F', '/IM', 'notplayer.exe'])
    follow(before); check('changed settings are kept', call('settings_get')['ok']['theme'] == 'light')
def follow(before):
    global app
    def newer():
        global app
        app = page('tauri.localhost', 5); v = call('app_info')['ok']['version']; return v != before and v
    after = wait(newer, 150, 2); check('the app updated itself and opened again', after, f'{before} -> {after}'); print('     version:', before, '->', after)
    if after: time.sleep(2); check('and offers nothing more', not app.js("!!document.querySelector('.home aside')")); check('settings are kept', call('settings_get')['ok']['theme'] in ('dark', 'light')); picture('updated')
try: {'sites': real_sites, 'update': update, 'replace': replace, 'shared': shared, 'search': real_search, 'probe': probe, 'start': start, 'photo': photo}.get(sys.argv[2] if len(sys.argv) > 2 else '', tests)()
except Exception as e:
    import traceback; traceback.print_exc(); check('test run finished', False, e)
    try: picture('error')
    except Exception: pass
print('FAILED: ' + ', '.join(fails) if fails else 'ALL PASSED'); sys.exit(bool(fails))
