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

### 方式二：离线使用（两个网址都打不开时用这个）

1. 到 [Releases](https://github.com/xShadowMoon/PetitPlanet-TileArt/releases/latest) 下载 `PetitPlanet-TileArt-vX.Y.Z.html`。
2. 双击，用浏览器打开就能用。

整个工具就是这一个文件，不联网也能用，可以直接转发给朋友。

### 画一张地砖画

1. **上传图片**：点选、拖进来或直接粘贴截图。只想要一部分，就在「原图」里拖一个框。
2. **定大小**：填宽或高，另一边按图片比例自动算，画不会变扁。
3. **选路面**：把自己还没有的路面取消勾选。
4. **修细节**：不满意的格子用画笔改掉。
5. **保存施工图**，进游戏照着铺。

---

## ✨ 功能

<p align="center">
  <img src="docs/screenshots/02-steps.png" alt="从原图到像素图，再到地砖效果" width="900"/>
</p>

- **细节保留**：缩小图片时会保住眼睛、轮廓线这类小细节，强度可调。
- **控制难度**：最多用几种路面可以自己定（2–24 种）。种类越少越好铺。
- **去背景**：自动去掉和图片边缘颜色相近的背景，也可以用魔棒、橡皮擦和恢复笔手动调整。
- **选择路面**：29 种路面、27 种印花，可以逐个勾选。已知要抽卡的「花野栖居花径路」默认不选。
- **手动改格子**：画笔、吸管、区域填充、同类全换，支持撤销和重做（`Ctrl+Z` / `Ctrl+Y`）。往下滚着选路面时，画一直固定在旁边。
- **方便对照**：可以按住对比原图、显示网格线，点材料清单里的路面会在画上高亮。
- **导出**：施工图、效果图、像素图，材料清单可以一键复制。没做完可以保存工程，下次接着改。

### 施工图

四边都有行列编号，每 5 格一条粗线。每格标着路面代号，下面列出每种路面要铺多少块。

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
游戏里的路面颜色有限，比如没有纯黑和鲜艳的紫色，只能换成最接近的。路面颜色取自地图工具的俯视图，和游戏里看到的也可能有一点色差。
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
| [开发说明](docs/DEVELOPMENT.md) | 目录结构、生成网页、测试、转换原理、怎么加路面 |
| [更新日志](CHANGELOG.md) | 每个版本改了什么 |
| [贡献指南](CONTRIBUTING.md) | 反馈问题和提交代码的方式 |

---

## ⚖️ 免责声明与许可

- 本项目是玩家自制的非官方工具，与米哈游没有任何关联。
- 《星布谷地》的名称、路面图案等素材版权归米哈游所有，不在本项目的开源许可范围内。
- 代码基于 [MIT License](LICENSE) 开源。
