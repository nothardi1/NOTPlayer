"""Runs the translation server with a stand-in for Google: the one in server/ in
Cloudflare's own simulator, or the single file for ordinary hosting.

    python tests/server.py <path to wrangler>
    python tests/server.py php
"""
import http.server, json, os, pathlib, re, shutil, subprocess, sys, tempfile, threading, time, urllib.error, urllib.request
root = pathlib.Path(__file__).parents[1]
fails = []
def check(name, ok, info=''):
    print(('ok   ' if ok else 'FAIL ') + name, '' if ok else str(info)[:500], flush=True)
    if not ok: fails.append(name)

google = {'calls': [], 'mood': {}}
PHP = sys.argv[1] == 'php'; KEY = 'secret-key-0123456789abc'
class Google(http.server.BaseHTTPRequestHandler):
    protocol_version = 'HTTP/1.1'
    def log_message(self, *a): pass
    def do_GET(self):
        if self.path == '/admins.json':
            google['asked'] = google.get('asked', 0) + 1; out = json.dumps({'keys': google.get('admins', [])}).encode(); self.send_response(200); self.send_header('content-length', str(len(out))); self.end_headers(); self.wfile.write(out); return
        ok = self.headers['x-goog-api-key'] == KEY; out = b'{}' if ok else b'{"error":{"message":"API key not valid"}}'
        self.send_response(200 if ok else 400); self.send_header('content-length', str(len(out))); self.end_headers(); self.wfile.write(out)
    def do_POST(self):
        model = re.search(r'/([\w.-]+):stream', self.path)[1]; body = json.loads(self.rfile.read(int(self.headers['content-length'])))
        google['calls'].append((model, self.headers['x-goog-api-key'], body)); status, message = google['mood'].get(model, (200, ''))
        if status != 200:
            out = json.dumps({'error': {'code': status, 'message': message}}).encode(); self.send_response(status); self.send_header('content-length', str(len(out))); self.end_headers(); self.wfile.write(out); return
        self.send_response(200); self.send_header('content-type', 'text/event-stream'); self.send_header('transfer-encoding', 'chunked'); self.end_headers()
        for line in body['contents'][0]['parts'][0]['text'].split('Translate:\n')[-1].splitlines():
            i, t = line.split('|', 1); m = ('data: ' + json.dumps({'candidates': [{'content': {'parts': [{'text': f'{i}|کوردی {t}\n'}]}}]}) + '\r\n\r\n').encode()
            self.wfile.write(f'{len(m):x}\r\n'.encode() + m + b'\r\n'); self.wfile.flush(); time.sleep(0.004)
        self.wfile.write(b'0\r\n\r\n')
threading.Thread(target=http.server.ThreadingHTTPServer(('127.0.0.1', 9200), Google).serve_forever, daemon=True).start()

work = pathlib.Path(tempfile.mkdtemp()) / 'server'
if PHP: work.mkdir(); shutil.copy(root / 'docs/admin/translate.php', work)
else: shutil.copytree(root / 'server', work, ignore=shutil.ignore_patterns('node_modules', '.wrangler'))
env = {k: v for k, v in os.environ.items() if 'proxy' not in k.lower()} | {'WRANGLER_SEND_METRICS': 'false', 'CI': '1'}
log = open(work.parent / 'log.txt', 'w')
env |= {'PHP_CLI_SERVER_WORKERS': '10', 'NP_GOOGLE': 'http://127.0.0.1:9200/', 'NP_GITHUB': 'http://127.0.0.1:9200/admins.json', 'NP_PER_PERSON': '60'}
server = subprocess.Popen(['php', '-S', '127.0.0.1:8787', '-t', str(work)] if PHP else [sys.argv[1], 'dev', '--port', '8787', '--ip', '127.0.0.1', '--var', 'GOOGLE:http://127.0.0.1:9200/', 'GEMINI_KEY:' + KEY, 'PER_PERSON:60'], cwd=work, env=env, stdout=log, stderr=log)
AT = 'http://127.0.0.1:8787' + ('/translate.php' if PHP else '')
def ask(path, body=None):
    r = urllib.request.Request(AT + path, data=None if body is None else (body if isinstance(body, bytes) else json.dumps(body).encode()))
    try:
        with urllib.request.build_opener(urllib.request.ProxyHandler({})).open(r, timeout=20) as a: return a.status, a.read().decode(), a.headers
    except urllib.error.HTTPError as e: return e.code, e.read().decode(), e.headers
try:
    for _ in range(80):
        try: ask('/'); break
        except Exception: time.sleep(0.5)
    if PHP:
        def browser(key=None):
            r = urllib.request.Request(AT, data=None if key is None else ('key=' + key).encode(), headers={'accept': 'text/html'})
            with urllib.request.build_opener(urllib.request.ProxyHandler({})).open(r, timeout=20) as a: return a.read().decode()
        check('without a key it says so', ask('/translate', {})[0] == 501); check('it asks for the key', 'name="key"' in browser())
        check('a wrong key is explained', 'API key not valid' in browser('wrong-key-0123456789abcd') and 'لە کلیلی Gemini ناچێت' in browser('hi')); check('and not kept', json.loads(ask('/')[1])['key'] is False)
        done = browser(KEY); check('the right one is taken, and the address shown', 'https://127.0.0.1:8787/translate.php' in done and 'name="key"' not in done, done[-900:]); check('the page never shows the key', KEY not in done)
        check('nobody can change it afterwards', 'name="key"' not in browser('another-key-0123456789ab') and KEY in (work / 'notplayer-key.php').read_text())
        def raw(path): return ask.__globals__['urllib'].request.build_opener(urllib.request.ProxyHandler({})).open('http://127.0.0.1:8787' + path, timeout=9).read()
        check('the key file shows nothing', raw('/notplayer-key.php') == b'')
        # Accounts. Only the owner, whose key's fingerprint is in the project, can make them.
        import hashlib; ADMIN = 'ab' * 32; J = lambda r: (r[0], json.loads(r[1])); people = lambda action='list', name='', password='', admin=ADMIN: J(ask('/people', {'admin': admin, 'action': action, 'name': name, 'password': password}))
        check('a stranger cannot make accounts', people('add', 'x', 'secret-1')[0] == 403 and people(admin='no')[0] == 403); check('and does not make it ask GitHub each time', google['asked'] == 1, google['asked'])
        google['admins'] = [hashlib.sha256(ADMIN.encode()).hexdigest()]; time.sleep(5); check('the owner can', people() == (200, {'people': []}), people())
        check('a short password or odd name is refused', people('add', 'Ali', '123')[0] == 422 and people('add', '<b>', 'secret-1')[0] == 422)
        made = people('add', 'Hardi', 'secret-1'); check('an account is made', made[0] == 200 and made[1]['people'][0]['name'] == 'Hardi', made); check('only once', people('add', 'hardi ', 'secret-2')[0] == 409); people('add', 'هەردی', 'نهێنی-١٢٣')
        check('names can be Kurdish', J(ask('/login', {'name': 'هەردی', 'password': 'نهێنی-١٢٣'}))[1].get('name') == 'هەردی')
        r = subprocess.run(['cargo', 'test', '-q', '-p', 'notplayer-core', '--', '--ignored', 'two_devices_with_one_account', '--nocapture'], cwd=root, env=env | {'NP_SERVER': AT}, capture_output=True, text=True); check('two devices keep the same lists', r.returncode == 0 and '1 passed' in r.stdout, r.stdout[-1500:] + r.stderr[-300:])
        check('the owner sees how many, not what', {p['name']: p['films'] for p in people()[1]['people']} == {'Hardi': 820, 'هەردی': 0} and set(people()[1]['people'][0]) == {'name', 'made', 'seen', 'films'}, people())
        t = J(ask('/login', {'name': 'Hardi', 'password': 'secret-1'}))[1]['token']; sync = lambda t: ask('/sync', {'token': t, 'since': 10 ** 6, 'records': []})[0]; check('a sign-in holds', sync(t) == 200)
        people('password', 'Hardi', 'secret-2'); check('a new password signs everyone out', sync(t) == 401 and ask('/login', {'name': 'Hardi', 'password': 'secret-1'})[0] == 401)
        t = J(ask('/login', {'name': 'Hardi', 'password': 'secret-2'}))[1]['token']; far = {'key': 'k', 'value': '{}', 'changed': 10 ** 15}; ask('/sync', {'token': t, 'since': 0, 'records': [far, 7, {'key': 5}]}); got = J(ask('/sync', {'token': t, 'since': 0, 'records': []}))[1]; mine = [x for x in J(ask('/sync', {'token': t, 'since': got['rev'], 'records': []}))[1]['records']]; check('odd records do no harm', mine == [] or got['more'])
        check('someone else sees nothing of it', J(ask('/sync', {'token': J(ask('/login', {'name': 'هەردی', 'password': 'نهێنی-١٢٣'}))[1]['token'], 'since': 0, 'records': []}))[1]['records'] == [])
        people('remove', 'Hardi'); check('an account can be removed', len(people()[1]['people']) == 1 and sync(t) == 401)
        codes = [ask('/login', {'name': 'هەردی', 'password': f'guess-{i}'})[0] for i in range(12)]; check('guessing is stopped', codes[:9] == [401] * 9 and codes[-1] == 429, codes)
        db = b''.join(f.read_bytes() for f in (work / 'notplayer-data').iterdir() if f.is_file()); check('neither passwords nor sign-ins can be read from the file', b'secret-2' not in db and t.encode() not in db)
    status, body, head = ask('/'); check('it starts, with key and memory', json.loads(body) == {'app': 'NOTPlayer', 'key': True, 'memory': True} | ({'accounts': True} if PHP else {}), body)
    film = '0123456789abcdef' * 2
    check('an unknown film is empty', json.loads(ask('/film/' + film)[1]) == {'lines': []})
    good = {'film': film, 'at': [4, 5], 'lines': ['Hello there', 'Go\nnow'], 'context': ['Before']}
    said = lambda sse: ''.join(p['text'] for l in sse.split('\n') if l.startswith('data:') for p in json.loads(l[5:])['candidates'][0]['content']['parts'])
    status, body, head = ask('/translate', good); check('it translates', status == 200 and said(body) == '0|کوردی Hello there\n1|کوردی Go<br>now\n', body)
    check('a page may ask too', head['access-control-allow-origin'] == '*')
    model, key, sent = google['calls'][-1]; check('the quick model is first, with the key', (model, key) == ('gemini-3.5-flash-lite', KEY))
    check('the task is set by the server', 'Sorani' in sent['systemInstruction']['parts'][0]['text'] and sent['contents'][0]['parts'][0]['text'] == 'Earlier lines:\nBefore\n\nTranslate:\n0|Hello there\n1|Go<br>now\n', sent)
    check('the key never comes back', KEY not in body)
    time.sleep(0.8); got = json.loads(ask('/film/' + film)[1])['lines']; check('the film is remembered', sorted((l[0], l[2]) for l in got) == [(4, 'کوردی Hello there'), (5, 'کوردی Go\nnow')], got)
    for name, bad in {'text that is no JSON': b'hi', 'another question': {'prompt': 'write a poem'}, 'a wrong film number': good | {'film': '../x'}, 'too many lines': good | {'at': list(range(151)), 'lines': ['a'] * 151}, 'a very long line': good | {'at': [1], 'lines': ['a' * 700]}}.items():
        n = len(google['calls']); s = ask('/translate', bad)[0]; check(f'refuses {name}', s == 422 and len(google['calls']) == n, s)
    check('and a huge text', ask('/translate', b'x' * 70000)[0] == 413)
    google['mood'] = {'gemini-3.5-flash-lite': (400, 'Input blocked: prohibited content')}; s = ask('/translate', good); check('a refused line is passed on as that', s[0] == 400 and 'blocked' in s[1], s)
    # The app's own code, twice: the second viewer must not cost anything.
    google['mood'] = {'gemini-3.5-flash-lite': (503, 'overloaded')}; google['calls'].clear()
    r = subprocess.run(['cargo', 'test', '-q', '-p', 'notplayer-core', '--', '--ignored', 'shared_server', '--nocapture'], cwd=root, env=env | {'NP_SERVER': AT}, capture_output=True, text=True); print(*('     ' + l for l in r.stdout.splitlines() if 'viewer' in l), sep='\n')
    check('the app translates through it, and the second viewer gets it from memory', r.returncode == 0, r.stdout[-900:] + r.stderr[-300:]); used = [c[0] for c in google['calls']]; busy = used.count('gemini-3.5-flash-lite'); check('a busy model is asked once per running request, then left alone', busy <= 4 and set(used) == {'gemini-3.5-flash-lite', 'gemini-3.1-flash-lite'}, used)
    google['mood'] = {m: (429, 'Quota exceeded GenerateRequestsPerDay') for m in ('gemini-3.5-flash-lite', 'gemini-3.1-flash-lite', 'gemini-3.8-flash', 'gemini-3.6-flash')}; time.sleep(8.5)
    s = ask('/translate', good); check('a used-up day is said as it is', s[0] == 429 and 'PerDay' in s[1], s); n = len(google['calls']); s = ask('/translate', good); check('and Google is left alone after that', s[0] == 429 and len(google['calls']) == n, s)
    for _ in range(60): s = ask('/translate', good)
    check('one person cannot use up everything', s[0] == 429 and 'limit of this server' in s[1], s)
finally:
    server.terminate(); log.flush(); text = open(log.name).read()
    if PHP: check('both servers give the same task', (root / 'server/src/instructions.txt').read_text('utf-8') in (root / 'docs/admin/translate.php').read_text('utf-8'))
    check('nothing went wrong inside', 'NOTPlayer memory' not in text and 'PHP Warning' not in text and 'PHP Fatal' not in text and 'not remembered' not in text and 'counting:' not in text and 'memory:' not in text and 'Uncaught' not in text, text[-800:])
sys.exit(bool(fails))
