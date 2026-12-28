"""从 CHANGELOG.md 生成指定标签（如 v1.5.1）的 GitHub Release 说明。"""
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent


def build_notes(tag: str) -> str:
    text = (ROOT / 'CHANGELOG.md').read_text(encoding='utf-8')
    m = re.search(rf'^## {re.escape(tag)}\b.*?\n(.*?)(?=\n---\n|\n## v|\Z)', text, re.S | re.M)
    section = m.group(1).strip() if m else f'更新至 {tag}。'
    return f'''## 下载

| 用哪个 | 怎么用 |
| --- | --- |
| **电脑版（推荐）** | 下载下面的 `PetitPlanet-TileArt.exe`，双击就能用，不用安装。需要 Windows 10/11（已在用 `v1.5.0` 及以上版本的可直接在主界面右上角点「更新到 {tag}」） |
| **网页版** | 打开 <https://xbgd.shadowcary.com/>，国内可以直接打开，电脑和手机都能用 |

第一次打开时，Windows 可能提示「未知发布者」，因为软件没有买签名证书。点「更多信息」→「仍要运行」即可。

{section}

## 用之前看一眼

- 电脑版只看屏幕画面，不读游戏内存、不改游戏文件、不模拟键鼠；属非官方玩家视觉参考工具，请自行评估风险，介意者可直接使用网页版
- 快捷键是 `Ctrl+F7～F10`（标记完成/手动标对为 `F6`）；想单按 `F7～F10`，在「更多」里勾上「快捷键不用按 Ctrl」
- 「固定蓝图」打开时，蓝图钉在屏幕上，不会跟着地面走；镜头转回原来的角度才对得上
- 详细用法见[电脑版说明](https://github.com/xShadowMoon/PetitPlanet-TileArt/blob/main/desktop/README.md)
'''


if __name__ == '__main__':
    if len(sys.argv) < 2:
        sys.exit('用法: python scripts/release_notes.py v1.5.1 [输出文件]')
    out = build_notes(sys.argv[1])
    if len(sys.argv) >= 3:
        pathlib.Path(sys.argv[2]).write_text(out, encoding='utf-8', newline='\n')
    else:
        print(out)
