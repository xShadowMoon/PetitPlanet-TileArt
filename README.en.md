<div align="center">

# 🧩 PetitPlanet TileArt

**Turn any picture into path-tile art for Petit Planet, with a cell-by-cell building plan.**

[简体中文](README.md) | **English**

[![Latest Release](https://img.shields.io/github/v/release/xShadowMoon/PetitPlanet-TileArt?style=flat-square&color=7fbf4d)](https://github.com/xShadowMoon/PetitPlanet-TileArt/releases/latest)
[![Live](https://img.shields.io/badge/Live-Open%20the%20app-e8665a?style=flat-square)](https://xbgd.shadowcary.com/)
[![License](https://img.shields.io/badge/License-MIT-22c55e?style=flat-square)](LICENSE)
[![Privacy](https://img.shields.io/badge/Privacy-Images%20stay%20local-a855f7?style=flat-square)](#faq)

### [👉 Open the app](https://xbgd.shadowcary.com/)

Mirror (GitHub Pages, may need a VPN in mainland China): <https://xshadowmoon.github.io/PetitPlanet-TileArt/>

<img src="docs/screenshots/01-overview.png" alt="Main view: settings on the left, tile preview on the right" width="900"/>

</div>

> The app interface is in Chinese only for now.

---

## 🚀 Quick Start

- **Online:** open <https://xbgd.shadowcary.com/>. Nothing to install. Mirror: <https://xshadowmoon.github.io/PetitPlanet-TileArt/> (GitHub Pages, may need a VPN in mainland China).
- **Windows app:** download `PetitPlanet-TileArt.exe` from [Releases](https://github.com/xShadowMoon/PetitPlanet-TileArt/releases/latest) (Windows 10/11, no installation). It overlays the blueprint on the in-game ground, follows the camera, and marks right and wrong tiles. It only looks at the screen: no memory reading, no game file changes, no simulated input. The app is unsigned, so Windows may ask you to confirm the first launch.
- **Offline page:** save [index.html](https://raw.githubusercontent.com/xShadowMoon/PetitPlanet-TileArt/main/index.html) and open it in a browser. The whole web app is that one file.

1. **Upload** a picture (click, drag or paste). Drag a box on the original to crop it.
2. **Set the size.** The aspect ratio stays locked.
3. **Pick paths.** Untick the ones you do not own.
4. **Touch up** single cells with the brush.
5. **Save the plan** and build it in the game.

---

## ✨ Features

<p align="center">
  <img src="docs/screenshots/02-steps.png" alt="Original picture, pixel art, tile preview" width="900"/>
</p>

- **Auto-crop & clarity**: trims letterbox bars and large margins automatically, plus detail keeping, adaptive lightness gamut mapping, edge-preserving despeckle, and CIEDE2000 matching.
- **Image adjustments**: collapsible brightness, contrast, saturation, horizontal flip, and 90° rotation controls.
- **Difficulty control**: limit the number of path types (2–24), with quick size presets (`40 / 64 / 96 / 128`).
- **Background removal**: automatic (handles two-layer borders), plus magic wand, eraser and restore brush.
- **Path selection**: 29 paths and 27 prints, saved locally. The gacha-only path is off by default.
- **Manual editing**: `1×1 / 2×2 / 3×3` brush, horizontal symmetry, eyedropper, connected flood fill, replace-all, undo/redo (`Ctrl+Z` / `Ctrl+Y`), gridlines, distance minimap, and hold-to-compare original.
- **Interactive building & export**: click any material to highlight its cells; interactive row ruler & progress tracking in the building plan view; export building plan, tile preview, pixel art, copyable material list, and save/load project `.json`.

<p align="center">
  <img src="docs/screenshots/03-plan.png" alt="Cell-by-cell plan with row and column numbers and a material list" width="760"/>
</p>

---

## FAQ

<details>
<summary><b>Are my pictures uploaded?</b></summary>
<br/>
No. Everything runs in your browser.
</details>

<details>
<summary><b>Why do the colors differ from my picture?</b></summary>
<br/>
The game has a limited set of path colors, so each cell gets the closest one available. Colors are calibrated against the in-game item icons and may still differ slightly under in-game lighting.
</details>

---

## 📚 Documentation

[Development (Chinese)](docs/DEVELOPMENT.md) · [Changelog (Chinese)](CHANGELOG.md) · [Contributing](CONTRIBUTING.md)

---

## ⚖️ Disclaimer & License

- This is an unofficial fan-made tool, not affiliated with miHoYo / HoYoverse.
- The Petit Planet name and path artwork belong to miHoYo and are not covered by this project's license.
- The code is released under the [MIT License](LICENSE).
