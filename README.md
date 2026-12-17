<div align="center">

<img src="art/orange/arrow@2x.png" height="64" alt="">

# Paw Cursor

把整台电脑的鼠标指针换成猫爪。支持 macOS 和 Windows，8 种花色，一键还原。

Turn your system cursor into a cat paw — macOS & Windows.

<img src="art/orange/arrow@2x.png" height="40" alt="橘猫"> <img src="art/black/arrow@2x.png" height="40" alt="黑猫"> <img src="art/white/arrow@2x.png" height="40" alt="白猫"> <img src="art/calico/arrow@2x.png" height="40" alt="三花"> <img src="art/siamese/arrow@2x.png" height="40" alt="暹罗"> <img src="art/tuxedo/arrow@2x.png" height="40" alt="奶牛"> <img src="art/silver-tabby/arrow@2x.png" height="40" alt="银虎斑"> <img src="art/blue-white/arrow@2x.png" height="40" alt="蓝白">

</div>

## 功能

- 替换系统全部常用指针：箭头、文本、链接、等待、拖拽、禁止等
- 8 套内置猫爪，也可以放入自己的 `paw.json + PNG`
- 指针大小可调，还原后系统鼠标恢复原样
- Mac 菜单栏小应用 / Windows 托盘小应用，均附命令行
- Windows 版免管理员权限，单个 `.exe`

## 安装

从 [Releases](https://github.com/jasperxu3/paw-cursor/releases) 下载：

| 平台 | 文件 | 要求 |
|---|---|---|
| macOS | `PawCursor-<版本>-mac.zip` | macOS 14+ |
| Windows | `PawCursor-<版本>-windows-x64.zip` | Windows 10 / 11 x64 |

> Windows 首版未做代码签名，SmartScreen 提示时点「更多信息 → 仍要运行」。

## 从源码构建

```sh
# Mac（Swift 6）
mac/script/build-app.sh            # 产物在 build/PawCursor.app

# Windows（Rust）
cargo build --release --manifest-path windows/Cargo.toml

# 出图（一套源图同时出 Mac .cape 和 Windows .cur/.ani）
python3 -m venv tools/.venv && tools/.venv/bin/pip install -r tools/requirements.txt
tools/.venv/bin/python tools/build_assets.py art/orange --out build
```

更多说明：[Mac](mac/README.md) · [Windows](windows/README.md) · [出图脚本](tools/README.md)

## 目录

```
mac/       Swift 菜单栏应用与命令行
windows/   Rust 托盘应用、核心库与命令行
tools/     出图脚本
art/       每套猫爪的源图和热点表
site/      官网落地页
```

## 许可

[GPL-3.0](LICENSE)
