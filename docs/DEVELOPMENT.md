# 开发说明

## 目录结构

```text
PetitPlanet-TileArt/
├── index.html            # 构建生成的单文件网页（零依赖，可离线使用）
├── src/
│   ├── template.html     # HTML 骨架与占位符
│   ├── style.css         # 样式与浅色/深色主题变量
│   ├── color.js          # sRGB ↔ Lab 转换与 CIEDE2000 色差计算
│   ├── app.js            # 图像处理、交互编辑、施工打卡与导入导出逻辑
│   ├── palette.json      # 路面、印花和草地的颜色与 32×32 贴图
│   └── sample.jpg        # 内置「用示例图试试」压缩示例图
├── scripts/build.py      # 将 src/ 内联拼成根目录单个 index.html
├── tests/
│   ├── smoke.mjs         # 冒烟测试
│   ├── cdp.mjs           # 控制无头 Chrome
│   └── sample.png        # 测试用的示例图
└── docs/                 # 文档和截图
```

## 生成和测试

需要 Python 3（仅标准库）和 Node.js 22 以上，不用装其他依赖。测试会用到本机的 Chrome，不在默认位置时用环境变量 `CHROME_PATH` 指定。

```sh
python scripts/build.py          # 生成 index.html
python scripts/build.py --check  # 检查 index.html 是不是最新
node tests/smoke.mjs             # 测试主要功能
```

## 转换原理

1. **自动裁边与预处理**：上传时自动检测信箱黑边与大面积纯色留白；按需应用亮度/对比度/饱和度与翻转/旋转。
2. **缩成像素图**：每一格里的像素先分成两种主要颜色，挑和周围反差更大的那种（适度偏重深色）。两种颜色很接近时直接用平均色。「细节保留」决定小细节要占多大面积才会被留下。
3. **色域适配与挑路面**：将前景亮度 `p2 ~ p98` 柔性映射到选中路面的真实亮度区间，再用 `CIEDE2000` 色差做增量贪心删色，每次删掉使加权总色差增量最小的一种，直到剩下设定的数量。反差大的格子权重更高，所以眼睛和轮廓色不会先被删。
4. **替换与清理**：每格换成剩下的路面里最接近的（可选蛇形限幅抖动或边缘保护去孤立杂点）。手动改过的格子最后盖上去。

## 加一种路面

在 `src/palette.json` 里加一项：

| 字段 | 说明 |
| --- | --- |
| `id` | 不重复的英文名 |
| `name` | 游戏里的名字 |
| `rgb` | 平均颜色，例如 `[240, 160, 104]` |
| `kind` | `road` 路面、`print` 印花、`grass` 草地 |
| `tex` | 32×32 贴图的 data URI |

要抽卡的路面，还要把 `id` 加进 `src/app.js` 里的 `GACHA`。改完运行 `python scripts/build.py` 重新生成网页。
