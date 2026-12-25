#!/bin/sh
# 部署网站时用：给 $1 里的电脑版生成 version.json。版本号取最新 Release 的标签
set -eu
exe="$1/PetitPlanet-TileArt.exe"
url=$(curl -fsSL --retry 5 --retry-delay 3 -o /dev/null -w '%{url_effective}' https://github.com/xShadowMoon/PetitPlanet-TileArt/releases/latest)
ver=${url##*/v}
case "$ver" in *[!0-9.]* | '') echo "版本号不对: $url" >&2; exit 1 ;; esac
printf '{"version":"%s","sha256":"%s","size":%s}\n' "$ver" "$(sha256sum "$exe" | cut -d' ' -f1)" "$(wc -c < "$exe" | tr -d ' ')" > "$1/version.json"
cat "$1/version.json"
