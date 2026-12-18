"""把 src/palette.json 填进 src/template.html，生成根目录的 index.html。

python scripts/build.py          生成
python scripts/build.py --check  只检查 index.html 是不是最新（CI 用）
"""
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
palette = json.loads((ROOT / 'src/palette.json').read_text(encoding='utf-8'))
data = json.dumps(palette, ensure_ascii=False).replace('<', '\\u003c')
html = (ROOT / 'src/template.html').read_text(encoding='utf-8').replace('__PALETTE__', data)
out = ROOT / 'index.html'

if '--check' in sys.argv:
    if out.read_text(encoding='utf-8') != html:
        sys.exit('index.html 不是最新的，请运行 python scripts/build.py')
    print('index.html 是最新的')
else:
    out.write_text(html, encoding='utf-8', newline='\n')
    print(f'index.html {len(html) // 1024} KB')
