# 猫爪鼠标 paw-cursor · 项目事实

把整台电脑的鼠标换成猫爪，可以选不同的猫爪。先做 Mac，再做 Windows。产品背景、阶段和任务在 Linear 项目「猫爪鼠标 paw-cursor｜Mac + Windows」（Yourpet 团队，P-YOU-19）；当前方案见 `docs/plans/v1.md`。

## 技术栈

- **Mac**：macOS 14+，Swift 6，SwiftPM（不用 Xcode 工程）。菜单栏小应用 + 命令行。替换系统鼠标走私有接口（[决定 0001](docs/decisions/0001-private-cursor-api.md)）。
- **出图**：Python 3 脚本，一套图同时出 Mac 的 `.cape` 和 Windows 的 `.cur`/`.ani`（Windows 文件可用 clickgen，MIT）。
- **Windows**：Windows 10/11（x64），Rust 原生 Win32（Cargo workspace 放 `windows/`，[决定 0002](docs/decisions/0002-windows-rust-native.md)）。免提权读写 `HKCU\Control Panel\Cursors` + `SPI_SETCURSORS`，单 `.exe` 绿色版（zip ≤ 3 MB）。方案见 `docs/plans/windows-v1.md`。

## 目录

| 目录 | 内容 |
|---|---|
| `mac/` | Mac 应用和命令行（SwiftPM 包） |
| `tools/` | 出图脚本 |
| `art/<猫爪名>/` | 每套猫爪的定稿源图（SVG/PNG）和热点表 `paw.json`；导出结果在 `build/<猫爪名>/`（由出图命令生成） |
| `windows/` | Windows 版（Rust Cargo workspace，核心库 + CLI + 托盘小应用） |
| `.github/` | CI 工作流（Windows 构建、云端换肤冒烟）与冒烟脚本 |
| `docs/plans/`、`docs/decisions/` | 方案、已拍板的技术决定 |

还没建的目录，第一个用到它的任务再建。任务书、总结、审查结论放 `.run/<任务>/`，生图候选、对比图、参考图放 `.run/assets/`；`.run/` 不进 git。

## 构建与验证

在仓库根目录运行。SwiftPM 命令都加 `--disable-sandbox`。

- 构建：`swift build --disable-sandbox --package-path mac --scratch-path .run/mac-app/build`
- 快测：`.run/mac-app/build/debug/paw-cursor validate art/orange`
- 全量单测：`swift test --disable-sandbox --package-path mac --scratch-path .run/mac-app/build`
- 打包菜单栏应用：`mac/script/build-app.sh`，按推荐顺序打入 8 套内置猫爪（只带 `paw.json` 和 PNG，不含 `.svg`），产物在 `build/PawCursor.app` 和 `build/PawCursor-mac.zip`
- 出图依赖（一次）：`python3 -m venv tools/.venv && tools/.venv/bin/python -m pip install -r tools/requirements.txt`
- 一套图出 Mac `.cape` 和 Windows 文件：`tools/.venv/bin/python tools/build_assets.py art/orange --out build`
- 校验已有出图结果：`tools/.venv/bin/python tools/build_assets.py --verify build/orange`
- 出图脚本单测：`tools/.venv/bin/python -m unittest discover -s tools/tests -v`

### Windows（Rust，macOS 本机也可跑单测与 Windows 目标交叉检查）

```bash
export PATH="$HOME/.cargo/bin:$PATH"
export CARGO_TARGET_DIR="$PWD/.run/windows-core-cli/target"

# 核心库全量单测（跨平台）
cargo test --manifest-path windows/Cargo.toml -p paw-cursor-core
# 全 workspace 单测（核心库 + CLI + 托盘应用）
cargo test --manifest-path windows/Cargo.toml --workspace
# Windows 目标静态检查（验证 Win32 代码与 windows-sys features）
cargo check --manifest-path windows/Cargo.toml --workspace --all-targets --target x86_64-pc-windows-msvc
# CLI 冒烟
cargo run --manifest-path windows/Cargo.toml -p paw-cursor-cli -- validate art/orange
cargo run --manifest-path windows/Cargo.toml -p paw-cursor-cli -- export orange --scale 0.75 --out .run/windows-core-cli/out-orange
```

命令行用法和真实桌面验收见 [Mac 打样说明](mac/README.md)。
Windows 命令行用法、CI 与 Windows 10/11 真机验收清单见 [Windows 说明](windows/README.md)。
出图格式、输出目录和校验项见 [出图脚本说明](tools/README.md)。

**真实桌面**：替换系统鼠标会改变设计师正在用的整台电脑。执行方只在任务书允许时运行「换上」，运行后必须立刻「还原」；单元测试不能调用真的注册接口。

## 许可

- 可以借鉴：tonsky/macos-cursors-comic-book（MIT，`capeapply.m` 作者 kgoh）、ful1e5/clickgen（MIT）。借鉴代码时在源文件和 README 注明出处。
- 不能用代码：Mousecape 原版和 Mousecape-swiftUI（禁止商用或再分发）。
- 设计师给的猫爪参考图是图库素材，只看风格，不能描、不能进仓库。

## 分支

远程仓库：GitHub 私密仓库 `jasperxu3/paw-cursor`，默认分支 `main`，日常开发分支 `dev`。所有任务都在本文件夹里做（不建别的工作区）：每个阶段一个分支 `wip/m<阶段号>`，由编排方切好，同一阶段的任务按顺序做、各改各的目录，阶段审查通过后由编排方提交并 PR 合进 `dev`；`main` 只在阶段完成时合入，每次要设计师同意。

## Linear 怎么记

和友宠项目同一套写法，见 Linear 项目概述末尾「任务怎么写」。

## 文档

| 文档 | 管什么 |
|---|---|
| `docs/plans/v1.md` | 第一版范围、阶段和取舍 |
| `docs/plans/windows-v1.md` | Windows 版方案（Rust 原生 Win32、双切片交付） |
| `docs/plans/ui-redesign-v1.md` | Mac/Windows 共用 UI、状态栏猫爪图标与交互逻辑定稿规范 |
| `docs/decisions/` | 已拍板的技术决定，一个决定一个文件 |

同一类规则只写在一份文档里，其他地方只放链接。改了代码导致文档过期，要同一次一起改。

## 踩过的坑

（暂无）
