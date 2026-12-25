<div align="center">

# 🧩 星布谷地地砖画生成器

**上传一张图，自动换成《星布谷地》里的路面，再照着施工图一格一格铺出来。**

**简体中文** | [English](README.en.md)

[![最新版本](https://img.shields.io/github/v/release/xShadowMoon/PetitPlanet-TileArt?style=flat-square&color=7fbf4d&label=最新版本)](https://github.com/xShadowMoon/PetitPlanet-TileArt/releases/latest)
[![在线使用](https://img.shields.io/badge/在线使用-打开网页-e8665a?style=flat-square)](https://xbgd.shadowcary.com/)
[![开源协议](https://img.shields.io/badge/协议-MIT-22c55e?style=flat-square)](LICENSE)
[![隐私](https://img.shields.io/badge/隐私-图片不上传-a855f7?style=flat-square)](#常见问题)

### [👉 点这里直接使用](https://xbgd.shadowcary.com/)

备用地址（GitHub Pages，国内可能需要魔法）：<https://xshadowmoon.github.io/PetitPlanet-TileArt/>

<img src="docs/screenshots/01-overview.png" alt="主界面：左边是设置，右边是铺好后的地砖效果" width="900"/>

</div>

---

## 🚀 快速开始

### 方式一：在线使用

打开 **<https://xbgd.shadowcary.com/>**，电脑和手机浏览器都可以，不用安装，国内可以直接打开。

备用地址：<https://xshadowmoon.github.io/PetitPlanet-TileArt/>（GitHub Pages，国内可能需要魔法）

### 方式二：电脑版（能把蓝图铺在游戏地面上）

到 [Releases](https://github.com/xShadowMoon/PetitPlanet-TileArt/releases/latest) 下载 `PetitPlanet-TileArt.exe`，双击就能用，不用安装，需要 Windows 10/11。网页版的功能它都有，不联网也能用。

<p align="center">
  <img src="docs/screenshots/05-blueprint.png" alt="照着蓝图铺：没铺的格子显示编号，铺对的打勾，铺错的画红框" width="760"/>
  <br/><sub>图为网页上的模拟演示，电脑版叠在真正的游戏画面上</sub>
</p>

- 蓝图自动贴住游戏里的格子，转镜头也跟着走；铺对打绿勾，铺错画红框。
- 角落有地砖编号图，写着每个编号是哪种砖、还差几块；大图自动分块，关掉以后能接着铺。
- 铺砖时菜单会缩成一小条，不挡画面；镜头摆正后可以点「固定蓝图」，怎么动镜头它都不动。
- 有新版时主界面右上角会提示，点一下就更新好。
- 只看屏幕画面，不读游戏内存、不改游戏文件、不模拟键鼠。
- 想先看看效果，可以在[网页](https://xbgd.shadowcary.com/)上点「先在网页上试试」。详细用法见[电脑版说明](desktop/README.md)。

第一次打开时 Windows 可能提示「未知发布者」，因为软件没有买签名证书。点「更多信息」→「仍要运行」即可；不放心的话，源码都在本仓库，可以自己编译。

### 方式三：离线网页

右键另存仓库里的 [index.html](https://raw.githubusercontent.com/xShadowMoon/PetitPlanet-TileArt/main/index.html)，双击用浏览器打开就能用。整个工具就是这一个文件，可以直接转发给朋友。

### 画一张地砖画

1. **上传图片**：点选、拖进来、粘贴截图，或点「用示例图试试」快速体验。会自动裁掉黑边和大留白，也可以在「原图」里手动拖框裁剪。
2. **定大小**：填宽或高，或点 `小 40 / 中 64 / 大 96 / 精细 128` 快捷尺寸，另一边按比例自动算，画不会变扁。
3. **选路面**：把自己还没有的路面取消勾选（会自动记住你的选择）。
4. **修细节**：不满意的格子用画笔（支持 `1×1 / 2×2 / 3×3` 与左右对称）、区域填充或同类全换改掉，配合右下角「远景缩略图」和「按住对比原图」微调。
5. **照着施工图铺**：可以直接在「施工图」里用逐行标尺和打卡功能边看边铺，或保存施工图 PNG 离线查看。

---

## ✨ 功能

<p align="center">
  <img src="docs/screenshots/02-steps.png" alt="从原图到像素图，再到地砖效果" width="900"/>
</p>

- **清晰度与防发糊**：上传自动裁掉黑边/大留白；结合「细节保留」「色域适配」「清理孤立杂点」与 `CIEDE2000` 色彩匹配，保住眼睛与轮廓、拉开明暗层次。
- **画面微调**：折叠面板支持亮度、对比度、饱和度微调以及水平翻转、90° 旋转。
- **控制难度**：最多用几种路面可以自己定（2–24 种），种类越少越好铺。
- **游戏里也像**：地砖效果按游戏里一格的真实样子画（棋格路每格一个圆圈、柏油路和花径砖路整片外圈一条边）；「游戏视角」按游戏里拉到最远时一屏能看到的格数显示；「近看也清楚」（默认打开）拉开深浅、少用花纹乱的路面、并掉零碎单格。
- **去背景**：自动去掉边缘背景（支持黑边 + 白底两层去除），也可以用魔棒、橡皮擦和恢复笔手动调整。
- **选择路面**：29 种路面、27 种印花逐个勾选并自动记住偏好；已知要抽卡的「花野栖居花径路」默认不选。
- **手动改格子**：画笔（`1×1 / 2×2 / 3×3`、左右对称）、吸管、区域填充（连通区域）、同类全换（全图替换），支持撤销/重做（`Ctrl+Z` / `Ctrl+Y`）、网格线与远景缩略图。
- **互动施工与导出**：点击材料清单高亮对应格子；施工图页支持逐行高亮标尺、本行材料统计与已铺打卡（自动记住进度）；支持导出施工图、效果图、像素图、复制材料清单，以及保存/读取工程文件（`.json`）。

### 施工图

四边都有行列编号，每 5 格一条粗线。每格标着路面代号，下面列出每种路面要铺多少块；在网页里还可以直接点行高亮定位和打卡记录进度。

<p align="center">
  <img src="docs/screenshots/03-plan.png" alt="逐格施工图，带行列编号、路面代号和材料清单" width="760"/>
</p>

<details>
<summary>展开看选路面和手动改格子的界面</summary>

<p align="center">
  <img src="docs/screenshots/04-editing.png" alt="选择路面和手动改格子" width="356"/>
</p>

</details>

---

## 常见问题

<details>
<summary><b>我的图片会被上传吗？</b></summary>
<br/>
不会。所有计算都在你自己的浏览器里完成，图片不会离开你的设备。
</details>

<details>
<summary><b>国内能打开在线版吗？</b></summary>
<br/>
能。主地址 <https://xbgd.shadowcary.com/> 国内可以直接打开。备用地址 GitHub Pages 在国内有时会很慢或打不开，可能需要魔法。都打不开时，请用上面的离线版。
</details>

<details>
<summary><b>眼睛或细节还是看不清怎么办？</b></summary>
<br/>
先把宽度调大，或者裁剪到只剩头像；再把「细节保留」调高。最后还差几格，用画笔手动点上。
</details>

<details>
<summary><b>为什么颜色和原图差很多？</b></summary>
<br/>
游戏里的路面颜色有限，比如没有纯黑和鲜艳的紫色，只能换成最接近的。路面颜色按游戏图鉴图标校过，和游戏里实际光照下看到的可能还有一点色差。
</details>

<details>
<summary><b>游戏里拉到最远也看不出画的是什么？</b></summary>
<br/>
游戏里镜头拉不远，砖缝和花纹会抢眼。保持「近看也清楚」打开，在「地砖效果」下面勾上「游戏视角」，把「一屏约几格宽」改成你在游戏里拉到最远时横着能看到的格数（电脑上大约 140 格），按这个效果调到满意再铺。图在一屏里占得太小时，砖块本身的花纹会盖过画面，适当加大宽度会更像。
</details>

<details>
<summary><b>「全部可免费获取路面」准确吗？</b></summary>
<br/>
目前只确认「花野栖居花径路」要抽卡，其余路面都暂时归在免费里。发现有错，欢迎<a href="https://github.com/xShadowMoon/PetitPlanet-TileArt/issues/new/choose">告诉我</a>。
</details>

---

## 📚 文档

| 文档 | 内容 |
| --- | --- |
| [电脑版说明](desktop/README.md) | 怎么把蓝图铺在游戏地面上、快捷键、已知限制 |
| [开发说明](docs/DEVELOPMENT.md) | 目录结构、生成网页、测试、转换原理、怎么加路面 |
| [更新日志](CHANGELOG.md) | 每个版本改了什么 |
| [贡献指南](CONTRIBUTING.md) | 反馈问题和提交代码的方式 |

---

## ⚖️ 免责声明与许可

- 本项目是玩家自制的非官方工具，与米哈游没有任何关联。
- 《星布谷地》的名称、路面图案等素材版权归米哈游所有，不在本项目的开源许可范围内。
- 代码基于 [MIT License](LICENSE) 开源。
