# 猫爪鼠标 paw-cursor

把整台电脑的鼠标换成猫爪，Mac 菜单栏应用 + Windows 托盘应用，可以切换不同猫爪。

## 技术栈

- **Mac**：macOS 14+，Swift 6，SwiftPM（不用 Xcode 工程）。菜单栏应用 + 命令行，见 [mac/README.md](mac/README.md)。
- **出图**：Python 3 脚本，一套图同时出 Mac `.cape` 和 Windows `.cur`/`.ani`，见 [tools/README.md](tools/README.md)。
- **Windows**：Windows 11 x64，Rust 原生 Win32（Cargo workspace 在 `windows/`），见 [windows/README.md](windows/README.md)。
- **官网**：[site/](site/README.md) 为静态落地页，猫爪素材从 `art/` 复制到 `site/assets/paws/`。

## 构建与测试

在仓库根目录运行。

Mac（SwiftPM 命令都加 `--disable-sandbox`）：

```sh
swift build --disable-sandbox --package-path mac
mac/.build/debug/paw-cursor validate art/orange
swift test --disable-sandbox --package-path mac
mac/script/build-app.sh
```

出图脚本：

```sh
python3 -m venv tools/.venv
tools/.venv/bin/python -m pip install -r tools/requirements.txt
tools/.venv/bin/python tools/build_assets.py art/orange --out build
tools/.venv/bin/python tools/build_assets.py --verify build/orange
tools/.venv/bin/python -m unittest discover -s tools/tests -v
```

Windows（macOS 上可跑跨平台单测和 Windows 目标静态检查）：

```sh
cargo test --manifest-path windows/Cargo.toml --workspace
cargo check --manifest-path windows/Cargo.toml --workspace --all-targets --target x86_64-pc-windows-msvc
cargo build --manifest-path windows/Cargo.toml --release -p paw-cursor-cli -p paw-cursor-app
```

## 硬规则

- 替换系统鼠标会改变整台电脑：只有明确要求时才运行换上（`apply`），换上后立刻还原（`restore`）；单元测试不能调用真实的系统光标注册接口。
- 不能用 Mousecape 原版和 Mousecape-swiftUI 的代码。借鉴 MIT 代码（kgoh 的 `capeapply`、ful1e5/clickgen）时在源文件和 README 注明出处。
- 不要把第三方图库或参考图放进仓库。
- 改了代码导致文档过期，同一次一起改。
