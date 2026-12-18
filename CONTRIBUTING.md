# 贡献指南

## 反馈问题

到 [Issues](https://github.com/xShadowMoon/PetitPlanet-TileArt/issues/new/choose) 选一个模板填写。最需要的反馈是：

- 哪些路面要抽卡或付费才有
- 哪种路面的颜色和游戏里差得多（最好附游戏截图）

## 提交代码

1. 改 `src/` 里的文件，不要直接改根目录的 `index.html`，它是生成出来的。
2. 生成网页并跑测试：

   ```sh
   python scripts/build.py
   node tests/smoke.mjs
   ```

3. 提交说明用 [Conventional Commits](https://www.conventionalcommits.org/) 格式，例如 `feat(editor): add line tool`。

目录结构和原理见 [开发说明](docs/DEVELOPMENT.md)。
