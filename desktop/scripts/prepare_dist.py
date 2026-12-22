#!/usr/bin/env python3
"""Prepare desktop/dist and Tauri app icons directly from the repo's single-file web build."""

from __future__ import annotations

import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
DESKTOP = ROOT / "desktop"
DIST = DESKTOP / "dist"
UI = DESKTOP / "ui"
ICONS = DESKTOP / "src-tauri" / "icons"


def ensure_web_build() -> None:
    subprocess.run([sys.executable, str(ROOT / "scripts" / "build.py")], check=True, cwd=ROOT)


def copy_frontend() -> None:
    if DIST.exists():
        shutil.rmtree(DIST)
    DIST.mkdir(parents=True, exist_ok=True)
    for name in ("index.html", "favicon.ico", "apple-touch-icon.png"):
        src = ROOT / name
        if src.exists():
            shutil.copy2(src, DIST / name)
    for html in ("overlay.html", "dock.html"):
        shutil.copy2(UI / html, DIST / html)
    print(f"Prepared {DIST} ({len(list(DIST.iterdir()))} files)")


def build_icons() -> None:
    ICONS.mkdir(parents=True, exist_ok=True)
    ico_src = ROOT / "favicon.ico"
    if ico_src.exists() and not (ICONS / "icon.ico").exists():
        shutil.copy2(ico_src, ICONS / "icon.ico")

    # Generate high-res PNG icons if Pillow is available (CI installs or uses committed icons)
    src_png = ROOT / "apple-touch-icon.png"
    if not src_png.exists():
        src_png = ROOT / "src" / "icon.png"
    if not src_png.exists():
        return
    try:
        from PIL import Image
    except ImportError:
        return

    im = Image.open(src_png).convert("RGBA")
    im.resize((32, 32), Image.Resampling.LANCZOS).save(ICONS / "32x32.png", "PNG")
    im.resize((128, 128), Image.Resampling.LANCZOS).save(ICONS / "128x128.png", "PNG")
    im.resize((256, 256), Image.Resampling.LANCZOS).save(ICONS / "128x128@2x.png", "PNG")
    im.save(
        ICONS / "icon.ico",
        format="ICO",
        sizes=[(16, 16), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)],
    )
    print(f"Generated Tauri icons in {ICONS}")


def main() -> None:
    ensure_web_build()
    copy_frontend()
    build_icons()


if __name__ == "__main__":
    main()
