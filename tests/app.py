"""Runs the real app on Linux (debug build) and checks the parts a browser preview cannot:
commands, permissions, the page view, finding subtitles and translating them.

    xvfb-run python tests/app.py target/debug/notplayer tests/site
"""
import functools, http.server, json, os, pathlib, subprocess, sys, threading, time, urllib.request
binary, site = pathlib.Path(sys.argv[1]).resolve(), pathlib.Path(sys.argv[2]).resolve()
from files import Quiet
class Model(http.server.BaseHTTPRequestHandler):
    """Answers like an OpenAI-style service. Busy on the first call, to exercise the retry."""
    calls = 0
    def log_message(self, *a): pass
    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers['content-length'])))
        Model.calls += 1
        if Model.calls == 1:
            self.send_response(503); self.end_headers(); return
        ask = [l.split('|', 1) for l in body['messages'][1]['content'].split('Translate:\n')[-1].splitlines()]
        lines = '\n'.join(f'{i}|دێڕی كوردی: {t}' for i, t in ask)
        out = json.dumps({'choices': [{'message': {'content': '```\n' + lines + '\n```'}}]}).encode()
        self.send_response(200); self.send_header('content-type', 'application/json'); self.end_headers(); self.wfile.write(out)
for port, h in ((8931, functools.partial(Quiet, directory=str(site))), (8932, functools.partial(Quiet, directory=str(site))), (9100, Model)):
    threading.Thread(target=http.server.ThreadingHTTPServer(('127.0.0.1', port), h).serve_forever, daemon=True).start()

home = pathlib.Path('/tmp/np-home'); subprocess.run(['rm', '-rf', home]); home.mkdir()
env = {**os.environ, 'HOME': str(home), 'XDG_CONFIG_HOME': str(home / 'c'), 'XDG_DATA_HOME': str(home / 'd'), 'XDG_CACHE_HOME': str(home / 'k'), 'WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS': '1'}
driver = subprocess.Popen([os.path.expanduser('~/.cargo/bin/tauri-driver')], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL); time.sleep(1.5)
def wd(method, path, body=None):
    r = urllib.request.Request('http://127.0.0.1:4444' + path, method=method, data=None if body is None else json.dumps(body).encode(), headers={'content-type': 'application/json'})
    try: return json.load(urllib.request.urlopen(r, timeout=60))['value']
    except urllib.error.HTTPError as e: raise RuntimeError(e.read().decode()[:400])
fails = []
def check(name, ok, info=''):
    print(('ok   ' if ok else 'FAIL ') + name, '' if ok else info, flush=True)
    if not ok: fails.append(name)
sid = None
try:
    sid = wd('POST', '/session', {'capabilities': {'alwaysMatch': {'browserName': 'wry', 'tauri:options': {'application': str(binary)}}}})['sessionId']
    run = lambda js: wd('POST', f'/session/{sid}/execute/async', {'script': 'const done=arguments[arguments.length-1];(async()=>{' + js + '})().then(r=>done({ok:r}),e=>done({err:e&&e.code?e:String(e)}))', 'args': []})
    call = lambda cmd, args='{}': run(f'return await window.__TAURI_INTERNALS__.invoke({json.dumps(cmd)},{args})')
    time.sleep(2)
    check('interface loads', run("return document.querySelectorAll('.home .tile, .home article').length").get('ok', 0) > 0)
    info = call('app_info'); check('commands answer', info.get('ok', {}).get('platform') == 'linux', info)
    s = call('settings_get')['ok']; s |= {'engine': 'compatible', 'baseUrl': 'http://127.0.0.1:9100/v1', 'model': 'test'}
    check('settings are stored', 'err' not in call('settings_set', json.dumps({'settings': s})) and call('settings_get')['ok']['model'] == 'test')
    check('only web pages open', 'err' in call('browser_open', '{"url":"file:///etc/passwd","bounds":{"x":0,"y":0,"width":9,"height":9}}'))
    wd('POST', f'/session/{sid}/refresh', {}); time.sleep(1.5)
    go = lambda url: run(f"const i=document.querySelector('form[role=search] input');i.value={json.dumps(url)};i.dispatchEvent(new Event('input',{{bubbles:true}}));await new Promise(r=>setTimeout(r,50));document.querySelector('form[role=search]').requestSubmit();return 1")
    go('http://localhost:8931/evil.html'); time.sleep(5)
    title = run("document.querySelector('.browser header .icon-btn').click();await new Promise(r=>setTimeout(r,400));return document.querySelector('.home').innerText").get('ok', '')
    check('a web page cannot call the app', 'result:' in title and 'LEAK' not in title, title[-200:])
    print('     page saw:', [l for l in title.splitlines() if 'result:' in l])
    go('http://localhost:8931/index.html'); time.sleep(7)
    st = call('browser_status').get('ok'); check('subtitles in a player frame are found', bool(st and st['tracks']), st)
    time.sleep(6)
    run("document.querySelector('.cc').click();return 1"); time.sleep(1)
    count = run("return document.querySelector('.count')?.innerText").get('ok'); check('they are translated without a click', count and count.replace('\u2066', '').replace('\u2069', '').startswith('20 لە 20'), count)
    subprocess.run(['ffmpeg', '-loglevel', 'error', '-y', '-f', 'x11grab', '-video_size', '1280x800', '-i', os.environ['DISPLAY'], '-frames:v', '1', '/tmp/app.png'])
    saved = run("[...document.querySelectorAll('aside .btn')].at(-1).click();await new Promise(r=>setTimeout(r,800));return document.querySelector('.toast')?.innerText").get('ok')
    files = list(home.rglob('*.ckb.srt')); check('the file is saved', bool(files), saved)
    if files: check('with Kurdish letters unified', 'کوردی' in files[0].read_text('utf-8-sig') and 'ك' not in files[0].read_text('utf-8-sig'))
    run("document.querySelector('.browser header .icon-btn').click();return 1"); time.sleep(1)
    def wait(what, seconds=30):
        end = time.time() + seconds
        while time.time() < end:
            try: last = what()
            except Exception: last = None
            if last: return last
            time.sleep(0.5)
        return False
    shot = lambda n: subprocess.run(['ffmpeg', '-loglevel', 'error', '-y', '-f', 'x11grab', '-video_size', '1280x800', '-i', os.environ['DISPLAY'], '-frames:v', '1', f'/tmp/app-{n}.png'])
    # Lists: a film that plays is remembered with name, episode, picture and place, and can be found by searching.
    already = call('library_get')['ok']['milliseconds']; s = call('settings_get')['ok']; call('settings_set', json.dumps({'settings': s | {'bookmarks': [{'title': 'Site', 'url': 'http://localhost:8931/'}]}})); wd('POST', f'/session/{sid}/refresh', {}); time.sleep(1.5); js = lambda c: run('return ' + c).get('ok')
    go('http://localhost:8931/night-train-s1e2.html'); began = time.time()
    check('a film page gets its two buttons', wait(lambda: js("[...document.querySelectorAll('.mark')].filter(b=>b.offsetParent).length") == 2, 25))
    js("void [...document.querySelectorAll('.mark')].filter(b=>b.offsetParent)[1].click()"); lib = lambda: call('library_get')['ok']
    plays = wait(lambda: (call('browser_status').get('ok') or {}).get('video'), 15)
    if plays:
        kept = wait(lambda: any(e['played'] for e in lib()['entries']), 45); time.sleep(4); js("void document.querySelector('.browser header .icon-btn').click()"); time.sleep(1.5); l = lib(); e = l['entries'][0] if l['entries'] else {}
        check('the episode is remembered', kept and (e['name'], e.get('season'), e.get('episode'), e['series']) == ('Night Train', 1, 2, True) and e['later'] and e['image'].endswith('/poster.png'), l)
        gone = (time.time() - began) * 1000; ran = l['milliseconds'] - already; check('and how long it was watched', 15000 <= ran <= gone, (ran, gone)); print('     watched:', ran, 'ms of', round(gone), 'at', e.get('position'))
        check('it is on top of the home screen, with its picture', wait(lambda: 'Night Train' in (js("document.querySelector('.last')?.innerText") or '') and js("!!document.querySelector('.last .poster img')"), 15), js("document.querySelector('.last')?.innerText")); shot('last')
    else: print('     this machine cannot play the test video; tests/device.py checks the rest'); js("void document.querySelector('.browser header .icon-btn').click()"); time.sleep(1.5)
    # A site that is empty without its scripts and hides its search box: the app has to use it like a person.
    ask = lambda: call('search_site', json.dumps({'url': 'http://127.0.0.1:8932/spa.html', 'hint': '', 'words': 'night train', 'turn': int(time.time() * 1000)})).get('ok') or {}
    began = time.time(); a = ask(); check('a scripted site is searched by typing', [f['name'] for f in a.get('found', [])] == ['Night Train'] and a['found'][0]['image'].endswith('/poster.png') and a['page'].endswith('?name=night%20train'), a); print('     took', round(time.time() - began, 1), 's')
    began = time.time(); a = ask(); check('also when the address it learned does not work', len(a.get('found', [])) == 1, a); print('     took', round(time.time() - began, 1), 's')
    # Only the test site may really be searched from here, not everyone's websites.
    js("""void (()=>{const real=window.fetch;window.asked=0;window.fetch=(u,o)=>String(u).includes('search_site')&&!String(o?.body).includes('localhost:8931')?(window.asked++,Promise.resolve(new Response('{"page":"","found":[]}',{headers:{'Tauri-Response':'ok','content-type':'application/json'}}))):real(u,o)})()""")
    go('night train'); found = wait(lambda: js("[...document.querySelectorAll('.search section')].find(s=>s.querySelector('h2').textContent==='Site')?.querySelectorAll('.film').length"), 40); check('one search looks into the sites of the list', found == 1, (found, js("document.querySelector('.search')?.innerText")))
    wait(lambda: js("!document.querySelector('.search progress')"), 60); check('and into all of them', js('window.asked') > 3, js('window.asked')); print('     search:', js("document.querySelector('.search .state')?.innerText"), '| with results:', js("[...document.querySelectorAll('.search .head h2')].map(h=>h.textContent).join(', ')")); shot('search')
    if plays:
        js("void document.querySelector('.search header .icon-btn').click()"); time.sleep(0.7); js("void document.querySelector('.last').click()"); at = e.get('position', 0)
        on = wait(lambda: (v := (call('browser_status').get('ok') or {}).get('video')) and v['time'] >= at - 1000 and v, 25); check('and it goes on where it stopped', on and at > 9000, (at, call('browser_status')))
        js("void document.querySelector('.browser header .icon-btn').click()"); time.sleep(1)
    for _ in range(40):
        sh = call('shield_status')['ok']
        if sh['rulesReady']: break
        time.sleep(1)
    check('full filter lists download in the background', sh['rulesReady'], sh)
finally:
    if sid:
        try: wd('DELETE', f'/session/{sid}')
        except Exception: pass
    driver.terminate()
sys.exit(bool(fails))
