"""Runs the real app (Linux debug build) and checks the parts a browser preview cannot:
commands, permissions, the page view, finding subtitles and translating them.

    xvfb-run python tests/app.py target/debug/notplayer /tmp/pagetest
"""
import functools, http.server, json, os, pathlib, subprocess, sys, threading, time, urllib.request
binary, site = pathlib.Path(sys.argv[1]).resolve(), pathlib.Path(sys.argv[2]).resolve()
(site / 'evil.html').write_text('''<!doctype html><title>start</title><script>
(async()=>{let r='no-bridge';const t=window.__TAURI_INTERNALS__;
if(t){try{const s=await t.invoke('settings_get');r='LEAK '+JSON.stringify(s).slice(0,40)}catch(e){r='refused'}}
document.title='result:'+r})()</script>''')

class Quiet(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *a): pass
class Model(http.server.BaseHTTPRequestHandler):
    """Answers like an OpenAI-style service. Busy on the first call, to exercise the retry."""
    calls = 0
    def log_message(self, *a): pass
    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers['content-length'])))
        Model.calls += 1
        if Model.calls == 1:
            self.send_response(503); self.end_headers(); return
        ask = json.loads(body['messages'][1]['content'])
        lines = [{'i': x['i'], 't': 'دێڕی كوردی: ' + x['t']} for x in ask['translate']]
        out = json.dumps({'choices': [{'message': {'content': '```json\n' + json.dumps(lines) + '\n```'}}]}).encode()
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
    check('interface loads', run("return document.querySelectorAll('.home .tile').length").get('ok', 0) >= 9)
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
    count = run("return document.querySelector('.count')?.innerText").get('ok'); check('they are translated without a click', count and '٢٠ لە ٢٠' in count, count)
    subprocess.run(['ffmpeg', '-loglevel', 'error', '-y', '-f', 'x11grab', '-video_size', '1280x800', '-i', os.environ['DISPLAY'], '-frames:v', '1', '/tmp/app.png'])
    saved = run("[...document.querySelectorAll('aside .btn')].at(-1).click();await new Promise(r=>setTimeout(r,800));return document.querySelector('.toast')?.innerText").get('ok')
    files = list(home.rglob('*.ckb.srt')); check('the file is saved', bool(files), saved)
    if files: check('with Kurdish letters unified', 'کوردی' in files[0].read_text('utf-8-sig') and 'ك' not in files[0].read_text('utf-8-sig'))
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
