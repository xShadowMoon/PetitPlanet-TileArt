"""把 src/ 下的样式、脚本、色板和示例图内联进 src/template.html，生成根目录的单文件 index.html。

python scripts/build.py          生成
python scripts/build.py --check  只检查 index.html 是不是最新（CI 用）
python scripts/build.py --toy    生成 B 站 Toy 更新包 dist/toy.zip（没有站外链接，脚本样式拆成独立文件）
"""
import base64
import hashlib
import json
import re
import shutil
import sys
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SRC = ROOT / 'src'

palette = json.loads((SRC / 'palette.json').read_text(encoding='utf-8'))
palette_json = json.dumps(palette, ensure_ascii=False).replace('<', '\\u003c')
flowers = json.loads((SRC / 'flowers.json').read_text(encoding='utf-8'))
flowers_json = json.dumps(flowers, ensure_ascii=False).replace('<', '\\u003c')
items = json.loads((SRC / 'items.json').read_text(encoding='utf-8'))
items_json = json.dumps(items, ensure_ascii=False, separators=(',', ':')).replace('<', '\\u003c')
sample_b64 = base64.b64encode((SRC / 'sample.jpg').read_bytes()).decode('ascii')
sample_uri = f'data:image/jpeg;base64,{sample_b64}'
icon_b64 = base64.b64encode((SRC / 'icon.png').read_bytes()).decode('ascii')
icon_uri = f'data:image/png;base64,{icon_b64}'
style = (SRC / 'style.css').read_text(encoding='utf-8').strip()
color_js = (SRC / 'color.js').read_text(encoding='utf-8').strip()
app_js = (SRC / 'app.js').read_text(encoding='utf-8').strip()

demo_js = (SRC / 'demo.js').read_text(encoding='utf-8').strip()
land_js = (SRC / 'land.js').read_text(encoding='utf-8').strip()

html = (SRC / 'template.html').read_text(encoding='utf-8')


def fill(html, pairs):
    for token, value in pairs:
        if token not in html:
            sys.exit(f'src/template.html 缺少占位符: {token}')
        html = html.replace(token, value)
    return html


def build_toy():
    """B 站 Toy 禁止站外链接和 exe，所以 site 标记之间的内容整段去掉，换上 toy 标记里的。"""
    page = re.sub(r'<!--site-->.*?<!--/site-->\n?', '', html, flags=re.S)
    page = re.sub(r'<!--toy(.*?)toy-->', r'\1', page, flags=re.S)
    demo = re.sub(r'/\*site\*/.*?/\*/site\*/\n?', '', demo_js, flags=re.S)
    demo = demo.split('\n', 1)[1]  # 去掉开头那行提到站外入口的注释
    toy_js = (SRC / 'toy.js').read_text(encoding='utf-8').strip()
    app = re.sub(r'/\*site\*/.*?/\*/site\*/\n?', '', app_js, flags=re.S)
    script = '{\n' + '\n'.join([toy_js, color_js, app, demo]) + '\n}\n'
    out = ROOT / 'dist' / 'toy'
    shutil.rmtree(out, ignore_errors=True)
    (out / 'assets').mkdir(parents=True)

    def asset(name, ext, data):
        data = data.encode('utf-8') if isinstance(data, str) else data
        path = f'assets/{name}-{hashlib.sha256(data).hexdigest()[:10]}.{ext}'
        (out / path).write_bytes(data)
        return './' + path

    page = re.sub(r'<style>\n/\*__STYLE__\*/\n</style>', f'<link rel="stylesheet" href="{asset("style", "css", style)}">', page)
    page = re.sub(r'<script>\n\{\n/\*__COLOR_JS__\*/.*?</script>', lambda m: f'<script src="{asset("app", "js", script)}"></script>', page, flags=re.S)
    page = page.replace('href="favicon.ico"', 'href="./favicon.ico"').replace('"apple-touch-icon.png"', '"./apple-touch-icon.png"')
    page = fill(page, [('__ICON__', icon_uri), ('__PALETTE__', palette_json), ('__FLOWERS__', flowers_json), ('__SAMPLE__', sample_uri)])
    left = re.findall(r'https?://[^\s"\'`)<]+', page + script + style)
    bad = [u for u in left if not u.startswith(('http://www.w3.org/', 'https://s1.hdslb.com/'))]
    if bad or '__' in re.sub(r'__PP_\w+|__TAURI_INTERNALS__', '', page) or re.search(r'\.exe\b', page + script):
        sys.exit(f'Toy 版里还有站外链接、exe 或没填的占位符: {bad}')
    (out / 'index.html').write_text(page, encoding='utf-8', newline='\n')
    for name in ('favicon.ico', 'apple-touch-icon.png'):
        shutil.copy2(ROOT / name, out / name)
    with zipfile.ZipFile(ROOT / 'dist' / 'toy.zip', 'w', zipfile.ZIP_DEFLATED) as z:
        for f in sorted(out.rglob('*')):
            if f.is_file():
                z.write(f, f.relative_to(out).as_posix())
    zip_kb = (ROOT / 'dist' / 'toy.zip').stat().st_size // 1024
    page_kb = len(page.encode('utf-8')) // 1024
    print(f'dist/toy.zip {zip_kb} KB，index.html {page_kb} KB')
    if zip_kb > 45 * 1024:
        sys.exit(f'dist/toy.zip 体积过大（{zip_kb} KB），接近 B 站 Toy 50MB 上限')


if '--toy' in sys.argv:
    build_toy()
    sys.exit()

html = re.sub(r'<!--/?site-->|\n?<!--toy.*?toy-->', '', html, flags=re.S)
demo_js = re.sub(r'/\*/?site\*/\n?', '', demo_js)
html = fill(html, [
    ('/*__STYLE__*/', style),
    ('__ICON__', icon_uri),
    ('__PALETTE__', palette_json),
    ('__FLOWERS__', flowers_json),
    ('__ITEMS__', items_json),
    ('__SAMPLE__', sample_uri),
    ('/*__COLOR_JS__*/', color_js),
    ('/*__APP_JS__*/', re.sub(r'/\*/?site\*/\n?', '', app_js)),
    ('/*__LAND_JS__*/', land_js),
    ('/*__DEMO_JS__*/', demo_js),
])

out = ROOT / 'index.html'
size_kb = len(html.encode('utf-8')) // 1024

if '--check' in sys.argv:
    if out.read_text(encoding='utf-8') != html:
        sys.exit('index.html 不是最新的，请运行 python scripts/build.py')
    print(f'index.html 是最新的（{size_kb} KB）')
else:
    out.write_text(html, encoding='utf-8', newline='\n')
    print(f'index.html {size_kb} KB')

if size_kb > 900:
    print(f'警告：index.html 体积已达 {size_kb} KB，建议检查内联资源大小', file=sys.stderr)
