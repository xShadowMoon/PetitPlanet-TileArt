"""把 src/ 下的样式、脚本、色板和示例图内联进 src/template.html，生成根目录的单文件 index.html。

python scripts/build.py          生成
python scripts/build.py --check  只检查 index.html 是不是最新（CI 用）
"""
import base64
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SRC = ROOT / 'src'

palette = json.loads((SRC / 'palette.json').read_text(encoding='utf-8'))
palette_json = json.dumps(palette, ensure_ascii=False).replace('<', '\\u003c')
flowers = json.loads((SRC / 'flowers.json').read_text(encoding='utf-8'))
flowers_json = json.dumps(flowers, ensure_ascii=False).replace('<', '\\u003c')
sample_b64 = base64.b64encode((SRC / 'sample.jpg').read_bytes()).decode('ascii')
sample_uri = f'data:image/jpeg;base64,{sample_b64}'
icon_b64 = base64.b64encode((SRC / 'icon.png').read_bytes()).decode('ascii')
icon_uri = f'data:image/png;base64,{icon_b64}'
style = (SRC / 'style.css').read_text(encoding='utf-8').strip()
color_js = (SRC / 'color.js').read_text(encoding='utf-8').strip()
app_js = (SRC / 'app.js').read_text(encoding='utf-8').strip()

demo_js = (SRC / 'demo.js').read_text(encoding='utf-8').strip()

html = (SRC / 'template.html').read_text(encoding='utf-8')
for token, value in [
    ('/*__STYLE__*/', style),
    ('__ICON__', icon_uri),
    ('__PALETTE__', palette_json),
    ('__FLOWERS__', flowers_json),
    ('__SAMPLE__', sample_uri),
    ('/*__COLOR_JS__*/', color_js),
    ('/*__APP_JS__*/', app_js),
    ('/*__DEMO_JS__*/', demo_js),
]:
    if token not in html:
        sys.exit(f'src/template.html 缺少占位符: {token}')
    html = html.replace(token, value)

out = ROOT / 'index.html'

if '--check' in sys.argv:
    if out.read_text(encoding='utf-8') != html:
        sys.exit('index.html 不是最新的，请运行 python scripts/build.py')
    print('index.html 是最新的')
else:
    out.write_text(html, encoding='utf-8', newline='\n')
    print(f'index.html {len(html) // 1024} KB')
