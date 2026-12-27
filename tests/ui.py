"""Clicks through the interface with sample answers, on a desktop and a phone screen."""
import pathlib, sys
from playwright.sync_api import sync_playwright
out = pathlib.Path(sys.argv[1]); out.mkdir(parents=True, exist_ok=True)
fails = []
def check(name, ok, info=''):
    print(('ok   ' if ok else 'FAIL ') + name, '' if ok else info)
    if not ok: fails.append(name)
with sync_playwright() as p:
    b = p.chromium.launch(executable_path='/usr/bin/google-chrome', args=['--autoplay-policy=no-user-gesture-required'])
    for size, (w, h) in {'desk': (1280, 800), 'phone': (390, 844), 'tablet': (820, 1100)}.items():
        ctx = b.new_context(viewport={'width': w, 'height': h}, has_touch=size != 'desk')
        pg = ctx.new_page(); errors = []
        pg.on('pageerror', lambda e: errors.append(str(e)))
        shot = lambda n: pg.screenshot(path=str(out / f'{size}-{n}.png'))
        fits = lambda: pg.evaluate("document.documentElement.scrollWidth <= innerWidth && [...document.querySelectorAll('.scroll')].every(e => e.scrollWidth <= e.clientWidth + 1)")
        pg.goto('http://localhost:4173/'); pg.wait_for_selector('.home'); pg.wait_for_timeout(500)
        shot('home'); check(f'{size}: home fits', fits())
        pg.fill('form[role=search] input', 'imn.iq'); pg.keyboard.press('Enter')
        pg.wait_for_selector('.browser'); pg.wait_for_timeout(700)
        check(f'{size}: opens the typed site', 'imn.iq' in pg.inner_text('.address'))
        pg.click('.cc'); pg.wait_for_timeout(3500); shot('panel'); check(f'{size}: panel fits', fits())
        pg.click('text=English'); pg.wait_for_timeout(200)
        pg.click('text=وەرگێڕان بۆ کوردی'); pg.wait_for_timeout(300)
        check(f'{size}: missing key is explained', 'کلیل' in pg.inner_text('[role=alert]')); shot('nokey')
        pg.evaluate("window.dispatchEvent(new CustomEvent('demo:browser',{detail:{type:'popup',url:'https://ads.example/x'}}))"); pg.wait_for_timeout(150)
        check(f'{size}: blocked window is reported', 'ads.example' in pg.inner_text('.strip'))
        pg.click('[aria-label="هێشتنەوە لە ماڵپەڕەکانم"]'); pg.click('[aria-label="گەڕانەوە بۆ سەرەکی"]'); pg.wait_for_timeout(200)
        check(f'{size}: star puts the site on the home screen', 'ماڵپەڕەکانم' in pg.inner_text('.home')); check(f'{size}: page is remembered', 'دوایین پەڕەکان' in pg.inner_text('.home'))
        pg.click('nav button:nth-child(4)'); pg.fill('input[type=password] >> nth=0', 'demo-key'); pg.wait_for_timeout(700); shot('settings'); check(f'{size}: settings fit', fits())
        pg.click('nav button:nth-child(3)'); pg.wait_for_timeout(200); shot('subs-empty')
        pg.set_input_files('.page input[type=file]', files=[{'name': 'Film.en.srt', 'mimeType': 'text/plain', 'buffer': b'1'}]); pg.wait_for_timeout(1300)
        check(f'{size}: translation starts by itself and fills in', pg.locator('textarea').first.input_value() == 'لە کوێ بوویت؟', pg.locator('textarea').first.input_value()); shot('subs')
        pg.click('nav button:nth-child(2)'); pg.wait_for_timeout(200); shot('player-empty')
        pg.set_input_files('.player input[type=file]', files=[str(pathlib.Path(__file__).parent / 'site/v.webm')]); pg.wait_for_timeout(500)
        pg.set_input_files('.player > input[type=file]', files=[{'name': 'Film.en.srt', 'mimeType': 'text/plain', 'buffer': b'1'}]); pg.wait_for_timeout(1800)
        check(f'{size}: player shows Kurdish subtitles', pg.locator('.subtitle').count() == 1 and any('\u0600' < c < '\u06ff' for c in pg.inner_text('.subtitle'))); shot('player')
        check(f'{size}: no errors', not errors, errors)
        ctx.close()
    pg = b.new_page(viewport={'width': 1280, 'height': 800})
    pg.goto('http://localhost:4173/'); pg.evaluate("sessionStorage.setItem('demo-settings', '{\"theme\":\"light\"}')"); pg.reload(); pg.wait_for_timeout(600); pg.screenshot(path=str(out / 'light-home.png'))
    b.close()
sys.exit(bool(fails))
