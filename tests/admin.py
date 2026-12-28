"""Uses the admin page like its owner would, with a stand-in for GitHub.

    python tests/admin.py <folder for pictures>
"""
import base64, functools, hashlib, http.server, json, pathlib, subprocess, sys, threading
from playwright.sync_api import sync_playwright
root = pathlib.Path(__file__).parents[1]; out = pathlib.Path(sys.argv[1]); out.mkdir(parents=True, exist_ok=True)
class Quiet(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *a): pass
threading.Thread(target=http.server.ThreadingHTTPServer(('127.0.0.1', 8940), functools.partial(Quiet, directory=str(root / 'docs'))).serve_forever, daemon=True).start()

hub = {'text': (root / 'tests/sites.json').read_text('utf-8'), 'sha': 'a1', 'saves': [], 'seen': []}
def github(route):
    r = route.request; path = r.url.split('/nothardi1/NOTPlayer/')[1].split('?')[0]; head = {'access-control-allow-origin': '*', 'access-control-allow-headers': '*', 'access-control-allow-methods': '*'}
    answer = lambda status, body: route.fulfill(status=status, headers=head, content_type='application/json', body=json.dumps(body))
    if r.method == 'OPTIONS': return answer(204, {})
    hub['seen'].append((r.method, path)); key = r.headers.get('authorization', '')
    if key == 'Bearer expired': return answer(401, {'message': 'Bad credentials'})
    if path == 'git/blobs': return answer(403, {'message': 'Resource not accessible'}) if key == 'Bearer readonly' else answer(201, {'sha': 'x'})
    if path == 'releases/latest': return answer(200, {'assets': [{'name': n} for n in hub.get('files', ['NOTPlayer-Setup.exe'])]})
    if path == 'data/admins.json' or path == 'contents/data/admins.json':
        if r.method == 'GET': return answer(200, {'content': base64.encodebytes(hub['admins'].encode()).decode(), 'sha': 'k'}) if hub.get('admins') else answer(404, {'message': 'Not Found'})
        hub['admins'] = base64.b64decode(json.loads(r.post_data)['content']).decode(); return answer(200, {'content': {'sha': 'k'}})
    if r.method == 'GET': return answer(200, {'content': base64.encodebytes(hub['text'].encode()).decode(), 'sha': hub['sha']})
    body = json.loads(r.post_data)
    if body['sha'] != hub['sha']: return answer(409, {'message': 'does not match'})
    hub['text'] = base64.b64decode(body['content']).decode(); hub['sha'] += '+'; hub['saves'].append(body['message']); answer(200, {'content': {'sha': hub['sha']}})

def people(route):
    """Like translate.php: only a key whose fingerprint is in the project counts."""
    ask = json.loads(route.request.post_data); answer = lambda status, body: route.fulfill(status=status, headers={'access-control-allow-origin': '*'}, body=json.dumps(body)); names = hub.setdefault('people', {})
    hub['pass'] = ask['admin']
    if hashlib.sha256(ask['admin'].encode()).hexdigest() not in json.loads(hub.get('admins') or '{}').get('keys', []): return answer(403, {'error': {'message': 'register'}})
    if ask['action'] == 'add':
        if ask['name'] in names: return answer(409, {'error': {'message': 'exists'}})
    if ask['action'] in ('add', 'password'):
        if len(ask['password']) < 6: return answer(422, {'error': {'message': 'password'}})
        names[ask['name']] = ask['password']
    if ask['action'] == 'remove': names.pop(ask['name'])
    answer(200, {'people': [{'name': n, 'made': 1, 'seen': 0, 'films': 3} for n in names]})
fails = []
def check(name, ok, info=''):
    print(('ok   ' if ok else 'FAIL ') + name, '' if ok else info)
    if not ok: fails.append(name)
sites = lambda: json.loads(hub['text'])['sections']
def until(pg, code):
    """The page forbids `eval`, which Playwright's own waiting needs."""
    for _ in range(60):
        if pg.evaluate(code): return
        pg.wait_for_timeout(100)
    raise TimeoutError(code)
with sync_playwright() as p:
    b = p.chromium.launch(executable_path='/usr/bin/google-chrome')
    for size, (w, ht) in {'desk': (1280, 860), 'phone': (390, 844)}.items():
        ctx = b.new_context(viewport={'width': w, 'height': ht}); pg = ctx.new_page(); errors = []
        pg.on('pageerror', lambda e: errors.append(str(e))); pg.on('console', lambda m: errors.append(m.text) if m.type == 'error' and 'Failed to load resource' not in m.text else None)
        ctx.route('https://api.github.com/**', github); ctx.route('https://www.google.com/**', lambda r: r.abort())
        worker = lambda r: r.fulfill(status=501, headers={'access-control-allow-origin': '*'}, body='{"error":{"message":"API key not valid"}}') if 'broken' in r.request.url else r.fulfill(headers={'access-control-allow-origin': '*'}, body='data: {"candidates":[{"content":{"parts":[{"text":"0|لە کوێ بوویت؟\\n"}]}}]}\r\n\r\n')
        ctx.route(lambda u: 'translate' in u and u.startswith('https://'), lambda r: people(r) if r.request.url.endswith('/people') else worker(r)); hub['people'] = {}; hub['admins'] = ''
        shot = lambda n: pg.screenshot(path=str(out / f'{size}-{n}.png'), full_page=n in ('editor', 'enter'))
        fits = lambda: pg.evaluate('document.documentElement.scrollWidth <= innerWidth')
        sign = lambda k: (pg.fill('input[type=password]', k), pg.click('form .main'))
        pg.goto('http://127.0.0.1:8940/'); pg.wait_for_selector('.enter'); shot('enter'); check(f'{size}: sign-in fits', fits())
        link = pg.get_attribute('a.btn', 'href'); check(f'{size}: the key form is filled in', 'contents=write' in link and 'target_name=nothardi1' in link, link)
        for key, word in (('expired', 'بەسەرچووە'), ('readonly', 'مۆڵەتی')):
            sign(key); until(pg, "document.querySelector('.problem').textContent"); check(f'{size}: a key that is {key} is explained', word in pg.inner_text('.problem')); check(f'{size}: and lets nobody in', pg.locator('.top').count() == 0)
        sign('good'); pg.wait_for_selector('.top'); check(f'{size}: shows the list', pg.locator('.tile').count() == sum(len(s['sites']) for s in sites())); check(f'{size}: nothing to save yet', pg.is_disabled('#save') and pg.locator('#undo').is_hidden())
        check(f'{size}: editor fits', fits()); shot('editor')
        # A wrong address, one that is there already, then a new one.
        url, name = pg.locator('.quick input').nth(0), pg.locator('.quick input').nth(1)
        url.fill('not a site'); pg.click('.quick .main'); check(f'{size}: a wrong address is explained', 'دروست نییە' in pg.inner_text('.quick .problem'))
        url.fill('https://www.viki.com/'); pg.click('.quick .main'); check(f'{size}: a double is noticed', 'Rakuten Viki' in pg.inner_text('.quick .problem'))
        url.fill(f'{size}.films.example/new'); name.focus(); name.fill('<b>فیلمی نوێ</b>'); pg.locator('.quick select').select_option('1'); pg.click('.quick .main')
        check(f'{size}: a site is added and shown as text', pg.locator('.tile.new b').inner_text() == '<b>فیلمی نوێ</b>'); shot('added')
        pg.locator('.tile.new').click(); d = pg.locator('dialog'); d.locator('input').nth(0).fill('فیلمی نوێ'); d.locator('input').nth(2).fill('فیلمی خۆڕایی'); d.locator('input').nth(3).fill('films.example/find'); d.get_by_text('باشە', exact=True).click(); check(f'{size}: a search address needs a place for the words', '{}' in d.locator('.problem').inner_text()); d.locator('input').nth(3).fill('films.example/find?q={}')
        d.get_by_text('+ بەستەرێکی خێرا').click(); d.locator('.part input').nth(0).fill('دراما'); d.locator('.part input').nth(1).fill('nope'); d.get_by_text('باشە', exact=True).click()
        check(f'{size}: a wrong shortcut is explained', d.locator('.problem').inner_text() != ''); d.locator('.part input').nth(1).fill('films.example/drama'); d.locator('select').select_option('0'); shot('edit'); check(f'{size}: dialog fits', pg.evaluate("(d=>d.scrollWidth<=d.clientWidth)(document.querySelector('dialog'))"))
        d.get_by_text('باشە', exact=True).click(); check(f'{size}: dialog closes', pg.locator('dialog').count() == 0)
        check(f'{size}: nothing is saved before pressing save', not any('films.example' in str(s) for s in sites()))
        pg.click('#save'); until(pg, "document.querySelector('#save').disabled && document.querySelector('.toast')")
        new = sites()[0]['sites'][-1]; check(f'{size}: it is saved as entered', new == {'title': 'فیلمی نوێ', 'url': f'https://{size}.films.example/new', 'about': 'فیلمی خۆڕایی', 'search': 'https://films.example/find?q={}', 'parts': [{'title': 'دراما', 'url': 'https://films.example/drama'}]}, new)
        check(f'{size}: with a clear note in the history', hub['saves'][-1] == 'Sites: add فیلمی نوێ', hub['saves'][-1])
        # One server for everyone's translations.
        box = pg.locator('#translator'); link = box.locator('a').last.get_attribute('href'); check(f'{size}: Cloudflare is one click away', link == 'https://deploy.workers.cloudflare.com/?url=https%3A%2F%2Fgithub.com%2Fnothardi1%2FNOTPlayer%2Ftree%2Fmain%2Fserver', link)
        with pg.expect_download() as got: box.get_by_text('دابەزاندنی فایل').click()
        check(f'{size}: the file for hosting downloads', got.value.suggested_filename == 'translate.php' and pathlib.Path(got.value.path()).read_bytes().startswith(b'<?php'))
        for typed, word in (('no site', 'yoursite.com'), ('broken.example/translate.php', 'API key not valid')):
            box.locator('input').fill(typed); box.locator('.main').click(); until(pg, "document.querySelector('#translator .problem').textContent"); check(f'{size}: {typed} is explained', word in box.locator('.problem').inner_text(), box.locator('.problem').inner_text())
        shot('translator'); box.locator('input').fill('films.example/translate.php/'); box.locator('.main').click(); until(pg, "!document.querySelector('#translator')"); pg.click('#save'); until(pg, "document.querySelector('#save').disabled"); pg.wait_for_timeout(200)
        check(f'{size}: a working server is saved', json.loads(hub['text']).get('translator') == 'https://films.example/translate.php' and hub['saves'][-1] == 'Sites: translate for everyone', hub['saves'][-1])
        # Accounts: the first time, the page has to prove that it belongs to the owner.
        acc = pg.locator('#accounts'); until(pg, "document.querySelector('#accounts form') && !document.querySelector('#accounts form').hidden"); check(f'{size}: the owner is known by a fingerprint, not by the GitHub key', hub['pass'] != 'good' and 'good' not in hub['admins'] and hub['pass'] not in hub['admins'])
        first = acc.locator('input').nth(1).input_value(); acc.locator('input').nth(1).fill('123'); acc.locator('input').nth(0).fill('Ali'); acc.locator('.main').click(); until(pg, "document.querySelector('#accounts .problem').textContent"); check(f'{size}: a short password is refused', '6' in acc.locator('.problem').inner_text())
        acc.locator('input').nth(1).fill(first); acc.locator('.main').click(); pg.wait_for_selector('dialog'); shot('account'); check(f'{size}: the new account is shown once, to pass on', 'Ali' in d.inner_text() and first in d.inner_text() and hub['people'] == {'Ali': first}); d.get_by_text('تەواو').click()
        check(f'{size}: and is in the list', pg.locator('.person').count() == 1 and pg.locator('.person b').inner_text() == 'Ali'); acc.scroll_into_view_if_needed(); shot('accounts'); check(f'{size}: accounts fit', fits())
        pg.locator('.person').click(); d.locator('input').fill('new-word-1'); d.get_by_text('گۆڕین', exact=True).click(); pg.wait_for_timeout(200); check(f'{size}: a password can be changed', hub['people'] == {'Ali': 'new-word-1'}); d.get_by_text('تەواو').click()
        pg.locator('.person').click(); d.get_by_text('سڕینەوەی هەژمار').click(); pg.wait_for_timeout(100); d.get_by_text('سڕینەوە', exact=True).click(); pg.wait_for_timeout(200); check(f'{size}: and an account removed', hub['people'] == {} and pg.locator('.person').count() == 0)
        pg.get_by_text('تاقیکردنەوە', exact=True).click(); pg.wait_for_selector('.fine'); check(f'{size}: it can be tested later', 'لە کوێ بوویت؟' in pg.inner_text('.fine')); shot('active'); pg.get_by_text('لابردن', exact=True).click(); d.get_by_text('لابردن', exact=True).click(); pg.click('#save'); until(pg, "document.querySelector('#save').disabled"); pg.wait_for_timeout(200); check(f'{size}: and removed', 'translator' not in hub['text'])
        # The key for Android, made in the browser.
        box = pg.locator('#android'); box.get_by_text('دروستکردنی کلیل').scroll_into_view_if_needed(); shot('phones')
        with pg.expect_download() as got: box.get_by_text('دروستکردنی کلیل').click()
        made = pathlib.Path(got.value.path()).read_text(); pg.wait_for_selector('#android ol'); box.scroll_into_view_if_needed(); shot('phones-key'); parts = [base64.b64decode(p) for p in made.split('.')]
        tool = lambda *a, data: subprocess.run(['openssl', *a], input=data, capture_output=True).stdout
        check(f'{size}: an Android key and its certificate belong together', len(parts) == 2 and tool('pkey', '-inform', 'DER', '-pubout', data=parts[0]) == tool('x509', '-inform', 'DER', '-noout', '-pubkey', data=parts[1]) != b''); check(f'{size}: the key fits', fits())
        pg.evaluate("navigator.clipboard.writeText = async (t) => { window.copied = t }"); box.get_by_text('کۆپیکردنی کلیل').click(); check(f'{size}: it can be copied', pg.evaluate('copied') == made); check(f'{size}: it goes nowhere by itself', not any('secret' in p for _, p in hub['seen']) and made not in hub['text'])
        pg.evaluate("localStorage.removeItem('android-key')")
        # Order, removal, undo.
        first = sites()[1]['sites'][0]['title']; pg.locator('.section').nth(1).locator('.tile').first.click(); d.get_by_text('دواتر').click(); d.get_by_text('پاشگەزبوونەوە').click()
        check(f'{size}: order changes', first in pg.locator('.section').nth(1).locator('.tile').nth(1).inner_text()); pg.click('#undo'); check(f'{size}: undo brings it back', first in pg.locator('.section').nth(1).locator('.tile').first.inner_text() and pg.is_disabled('#save'))
        pg.locator('.section').nth(0).locator('.tile').last.click(); d.get_by_text('سڕینەوە', exact=True).click(); pg.click('#save'); until(pg, "document.querySelector('#save').disabled"); pg.wait_for_timeout(200)
        check(f'{size}: a site can be removed', not any('films.example' in str(s) for s in sites()) and hub['saves'][-1].startswith('Sites: remove'))
        # Someone else saved in the meantime.
        pg.get_by_text('+ بەشێکی نوێ').click(); d.locator('input').fill('تاقیکردنەوە'); d.get_by_text('باشە', exact=True).click(); hub['sha'] = 'other'; pg.click('#save'); pg.wait_for_selector('dialog'); d.get_by_text('هێشتنەوەی هی ئێرە').click(); pg.wait_for_timeout(300); pg.click('#save'); until(pg, "document.querySelector('#save').disabled"); pg.wait_for_timeout(200)
        check(f'{size}: a change from elsewhere is not lost silently', sites()[-1]['title'] == 'تاقیکردنەوە')
        pg.locator('.section').last.get_by_text('دەستکاری').click(); d.get_by_text('سڕینەوەی بەش').click(); pg.click('#save'); pg.wait_for_timeout(300)
        pg.reload(); pg.wait_for_selector('.top'); check(f'{size}: stays signed in for this tab', True); check(f'{size}: the key is not kept on the device unasked', pg.evaluate('localStorage.length') == 0)
        pg.get_by_text('چوونە دەرەوە').click(); pg.wait_for_selector('.enter'); pg.reload(); pg.wait_for_selector('.enter'); check(f'{size}: signing out forgets the key', pg.evaluate('sessionStorage.length + localStorage.length') == 0)
        check(f'{size}: no errors', not errors, errors); ctx.close()
    b.close()
check('the list is unchanged after all this', json.loads(hub['text']) == json.loads((root / 'tests/sites.json').read_text('utf-8')))
sys.exit(bool(fails))
