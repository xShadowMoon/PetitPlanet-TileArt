# 开发说明

## 目录结构

```text
PetitPlanet-TileArt/
├── index.html            # 生成好的网页，GitHub Pages 直接用它
├── src/
│   ├── template.html     # 网页源码（界面和全部逻辑）
│   └── palette.json      # 路面、印花和草地的颜色与贴图
├── scripts/build.py      # 把 palette.json 填进 template.html
├── tests/
│   ├── smoke.mjs         # 冒烟测试
│   ├── cdp.mjs           # 控制无头 Chrome
│   └── sample.png        # 测试和截图用的示例图
└── docs/                 # 文档和截图
```

## 生成和测试

需要 Python 3 和 Node.js 22 以上，不用装其他依赖。测试会用到本机的 Chrome，不在默认位置时用环境变量 `CHROME_PATH` 指定。

```sh
python scripts/build.py          # 生成 index.html
python scripts/build.py --check  # 检查 index.html 是不是最新
node tests/smoke.mjs             # 测试主要功能
```

## 转换原理

1. **缩成像素图**：每一格里的像素先分成两种主要颜色，挑和周围反差更大的那种，深色优先。两种颜色很接近时直接用平均色。「细节保留」决定小细节要占多大面积才会被留下。
2. **挑路面**：在 Lab 颜色空间里比较颜色。从所有勾选的路面开始，每次删掉对画面影响最小的一种，直到剩下设定的数量。反差大的格子权重更高，所以眼睛的颜色不会先被删。
3. **替换**：每格换成剩下的路面里颜色最接近的。手动改过的格子最后盖上去。

## 加一种路面

在 `src/palette.json` 里加一项：

| 字段 | 说明 |
| --- | --- |
| `id` | 不重复的英文名 |
| `name` | 游戏里的名字 |
| `rgb` | 平均颜色，例如 `[240, 160, 104]` |
| `kind` | `road` 路面、`print` 印花、`grass` 草地 |
| `tex` | 32×32 贴图的 data URI |

要抽卡的路面，还要把 `id` 加进 `src/template.html` 里的 `GACHA`。改完重新生成网页。
