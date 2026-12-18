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
- **Offline:** download `PetitPlanet-TileArt-vX.Y.Z.html` from [Releases](https://github.com/xShadowMoon/PetitPlanet-TileArt/releases/latest) and open it in a browser. The whole app is that one file.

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

- **Detail keeping**: small features such as eyes and outlines survive the downscale. The strength is adjustable.
- **Difficulty control**: limit the number of path types (2–24).
- **Background removal**: automatic, plus magic wand, eraser and restore brush.
- **Path selection**: 29 paths and 27 prints. The one path known to be gacha-only is off by default.
- **Manual editing**: brush, eyedropper, area fill, replace-all, undo and redo (`Ctrl+Z` / `Ctrl+Y`). The preview stays in view while you scroll the settings.
- **Easy checking**: hold to compare with the original, show grid lines, click a path in the material list to highlight it.
- **Export**: building plan, tile preview, pixel art and a copyable material list. Projects can be saved and reopened.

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
The game has a limited set of path colors, so each cell gets the closest one available. Colors were sampled from a map tool's top-down view and may differ slightly from the game.
</details>

---

## 📚 Documentation

[Development (Chinese)](docs/DEVELOPMENT.md) · [Changelog (Chinese)](CHANGELOG.md) · [Contributing](CONTRIBUTING.md)

---

## ⚖️ Disclaimer & License

- This is an unofficial fan-made tool, not affiliated with miHoYo / HoYoverse.
- The Petit Planet name and path artwork belong to miHoYo and are not covered by this project's license.
- The code is released under the [MIT License](LICENSE).
