"""Drives Blocks in Hearth's web apps (hosts/hearth-apptheme/edit.js) in a real browser window: opens it, sizes, moves,
takes away, puts back, undoes, says something, keeps it, opens the app again. Used by test_web_edit.py where Playwright and
a browser are there; `python3 web_edit_probe.py OUT_DIR [APP...]` also takes pictures."""
import json
import os
import pathlib
import sys

HOSTS = pathlib.Path(__file__).resolve().parents[2]
THEME = (':root:root{color-scheme:dark;--bg:#171a21;--bg2:#1b2838;--panel:#1e2633;--panel2:#24303f;--panel3:#2a475e;--line:#32404f;--text:#dce5ed;'
         '--muted:#8f98a0;--faint:#646b72;--danger:#e5484d;--ember:#1a9fff;--accent:#1a9fff;--flame:#66c0f4;--ink:#06121d;--focus:#1a9fff;--r:4px;--font:Inter,sans-serif}')
# a page opened on its own: Tauri's side answers nothing
STUB = '''window.__TAURI__={core:{invoke:()=>new Promise(()=>{}),convertFileSrc:x=>x,Channel:function(){}},event:{listen:()=>Promise.resolve(()=>{}),emit:()=>Promise.resolve()},
 window:{getCurrentWindow:()=>({listen:()=>Promise.resolve(()=>{}),onCloseRequested:()=>Promise.resolve(()=>{}),setTitle(){},isFullscreen:()=>Promise.resolve(false)})},
 webviewWindow:{getCurrentWebviewWindow:()=>({listen:()=>Promise.resolve(()=>{})})}};
 document.addEventListener('DOMContentLoaded',()=>{const s=document.createElement('style');s.textContent=%s;document.head.appendChild(s)});
 window.__kept=null;window.__hearthEditApp={id:'t',name:%s};window.__hearthEditKept=%s;
 {const f=window.fetch.bind(window);window.fetch=(u,o)=>{u=String(u);if(u.indexOf('hearthedit:')!==0)return f(u,o);
  const q=u.indexOf('?q=')<0?null:JSON.parse(decodeURIComponent(u.split('?q=')[1]));let r={ok:true};
  if(/keep/.test(u)){window.__kept=q}else if(/say/.test(u)){const ask=q[1].kinds.map(k=>k.id);r={ok:true,kind:'do',do:[{op:'size',block:ask[0],size:'bigger'},{op:'move',block:ask[1],where:'bottom'}]}}else if(/get/.test(u))return Promise.reject(new Error('none'));
  return Promise.resolve({json:()=>Promise.resolve(r)})}}'''


def page(browser, file, name='Calculator', kept=None, size=(1100, 720)):
    pg = browser.new_page(viewport={'width': size[0], 'height': size[1]})
    pg.errors = []
    pg.on('pageerror', lambda e: pg.errors.append(str(e)))
    css = THEME + (HOSTS / 'hearth-apptheme/desktop.css').read_text()
    pg.add_init_script(STUB % (json.dumps(css), json.dumps(name), json.dumps(kept or {})))
    pg.add_init_script((HOSTS / 'hearth-apptheme/edit.js').read_text())
    pg.goto('file://' + str(HOSTS / file))
    pg.wait_for_timeout(500)
    return pg


def boxes(pg):
    """Each part's box in the app itself, by id."""
    return pg.evaluate('''() => { const s = window.__hearthEdit.state(), o = {}; const f = i => i[0] === '#' ? document.querySelector(i) : document.querySelector(i.replace(/~\\d+$/, ''));
        for (const p of s.parts) { const e = f(p.id); if (!e) continue; const r = e.getBoundingClientRect(); o[p.id] = [r.x, r.y, r.width, r.height].map(Math.round); } return o; }''')


def ed(pg, js):
    return pg.evaluate('() => { const el = document.querySelector("hearth-edit"), r = el && el.shadowRoot; ' + js + ' }')


def bx(pg, i):
    return ed(pg, 'const b = [...r.querySelectorAll(".bx")].find(x => x.dataset.id === %s); if (!b) return null; const q = b.getBoundingClientRect(); return [q.x, q.y, q.width, q.height];' % json.dumps(i))


def drag(pg, x0, y0, x1, y1, shot=None):
    pg.mouse.move(x0, y0)
    pg.mouse.down()
    for k in range(1, 7):
        pg.mouse.move(x0 + (x1 - x0) * k / 6, y0 + (y1 - y0) * k / 6)
    if shot:
        pg.screenshot(path=shot)
    pg.mouse.up()
    pg.wait_for_timeout(60)


def press(pg, text):
    ed(pg, 'const b = [...r.querySelectorAll("button")].find(x => x.textContent.includes(%s)); b.click();' % json.dumps(text))
    pg.wait_for_timeout(80)


def launch(p):
    for path in ('/usr/bin/google-chrome', '/usr/bin/chromium', '/usr/bin/google-chrome-stable'):
        if os.path.exists(path):
            return p.chromium.launch(executable_path=path)
    return p.chromium.launch()


def main():
    from playwright.sync_api import sync_playwright
    out = pathlib.Path(sys.argv[1])
    out.mkdir(parents=True, exist_ok=True)
    with sync_playwright() as p:
        b = launch(p)
        for a in sys.argv[2:]:
            pg = page(b, a, a.split('/')[-1][:-5].title())
            pg.wait_for_timeout(1500)
            n = a.replace('/ui/', '-')[:-5]
            pg.evaluate('window.__hearthEdit.open()')
            pg.wait_for_timeout(200)
            pg.screenshot(path=str(out / f'{n}.png'))
            print(n, [x['name'] for x in pg.evaluate('window.__hearthEdit.state().parts')], pg.errors[:1])
        b.close()


if __name__ == '__main__':
    main()
