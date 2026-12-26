#!/bin/sh
# 部署网站时用：给 $1 里的电脑版生成 version.json 和 _headers。版本号取最新 Release 的标签
set -eu
exe="$1/PetitPlanet-TileArt.exe"
url=$(curl -fsSL --retry 5 --retry-delay 3 -o /dev/null -w '%{url_effective}' https://github.com/xShadowMoon/PetitPlanet-TileArt/releases/latest)
ver=${url##*/v}
case "$ver" in *[!0-9.]* | '') echo "版本号不对: $url" >&2; exit 1 ;; esac

# 从 CHANGELOG.md 摘取对应版本的前 4 条更新要点，放到 version.json 里给软件内更新弹窗展示
notes=$(awk -v ver="$ver" '
  BEGIN { hit = 0; n = 0; out = "" }
  /^## v/ {
    if (hit) exit
    if (index($0, "## v" ver) == 1) { hit = 1; next }
  }
  hit && /^- / && n < 4 {
    s = substr($0, 3)
    sub(/\r$/, "", s)
    gsub(/\*\*/, "", s)
    gsub(/`/, "", s)
    gsub(/\\/, "\\\\", s)
    gsub(/"/, "\\\"", s)
    out = out (n ? "," : "") "\"" s "\""
    n++
  }
  END { printf "[%s]", out }
' CHANGELOG.md 2>/dev/null || printf '[]')

printf '{"version":"%s","sha256":"%s","size":%s,"notes":%s}\n' \
  "$ver" "$(sha256sum "$exe" | cut -d' ' -f1)" "$(wc -c < "$exe" | tr -d ' ')" "$notes" > "$1/version.json"

# 防止 CDN/浏览器缓存旧的 version.json 导致和刚下载的新版 exe 校验对不上
cat > "$1/_headers" << 'EOF'
/version.json
  Cache-Control: no-store, max-age=0
EOF

cat "$1/version.json"
