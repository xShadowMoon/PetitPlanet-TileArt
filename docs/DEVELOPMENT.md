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
│   ├── demo.js           # 网页上的蓝图试玩、电脑版下载入口
│   ├── toy.js            # 只进 B 站 Toy 版：安全区、存相册
│   ├── palette.json      # 路面、印花和草地的颜色与 32×32 贴图
│   └── sample.jpg        # 内置「用示例图试试」压缩示例图
├── scripts/build.py      # 将 src/ 内联拼成根目录单个 index.html
├── tests/
│   ├── smoke.mjs         # 冒烟测试
│   ├── demo.mjs          # 蓝图试玩和下载链接的测试
│   ├── desktop_ui.mjs    # 电脑版悬浮窗界面的测试
│   ├── toy.mjs           # B 站 Toy 更新包的测试
│   ├── cdp.mjs           # 控制无头 Chrome
│   └── sample.png        # 测试用的示例图
├── desktop/              # 电脑版（见 desktop/README.md）
└── docs/                 # 文档和截图
```

## 生成和测试

需要 Python 3（仅标准库）和 Node.js 22 以上，不用装其他依赖。测试会用到本机的 Chrome，不在默认位置时用环境变量 `CHROME_PATH` 指定。

```sh
python scripts/build.py          # 生成 index.html
python scripts/build.py --check  # 检查 index.html 是不是最新
node tests/smoke.mjs             # 测试主要功能
node tests/demo.mjs              # 测试网页上的蓝图试玩
```

## B 站 Toy 更新包

```sh
python scripts/build.py --toy    # 生成 dist/toy.zip，直接传到 Toy 发布平台
node tests/toy.mjs               # 模拟 B 站环境测试
```

Toy 禁止站外链接和 .exe，所以模板里 `<!--site-->` 之间的内容（GitHub、电脑版下载）在这个包里会去掉，换成 `<!--toy … toy-->` 里的；混进站外链接时生成会直接报错。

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
| `tex` | 一格路面在游戏里的样子（32×32 或 40×40 贴图的 data URI，取自图鉴图标） |
| `edge` | 可选，`true` 表示这种路面连成一片时只在整片外圈有一条边（如城市柏油路），这时还要给 `inner` |
| `inner` | 可选，`edge` 路面中间部分的贴图 |
| `busy` | 可选，0–1，纹理有多花，「近看也清楚」会少用花的路面 |

要抽卡的路面，还要把 `id` 加进 `src/app.js` 里的 `GACHA`。改完运行 `python scripts/build.py` 重新生成网页。

## 发布

- `xbgd.shadowcary.com`：Cloudflare Workers 静态资源，配置在 `wrangler.jsonc`。Cloudflare 连着本仓库，推送到 `main` 后自动把根目录的 `index.html` 发布上去，大约半分钟生效；网页不会被浏览器长时间缓存，刷新就是新版。
- 部署时会顺便下载 GitHub 最新 Release 里的 `PetitPlanet-TileArt.exe` 放到网站上，国内下载快。所以**先发 Release，再推 `main`**；Release 里的文件名不能改，网页的下载按钮靠它找最新版。
- GitHub Pages（`xshadowmoon.github.io/PetitPlanet-TileArt`）作为备用地址，照常从 `main` 发布。
- 所以改了 `src/` 记得先运行 `python scripts/build.py` 再提交，CI 也会检查。
