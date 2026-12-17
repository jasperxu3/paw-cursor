# Paw Cursor · Mac 菜单栏应用与命令行

需要 macOS 14+ 和 Swift 6。在仓库根目录运行：

```sh
swift build --disable-sandbox --package-path mac
mac/.build/debug/paw-cursor validate art/orange
swift test --disable-sandbox --package-path mac
```

打包菜单栏应用（把 `art/` 下 8 套内置猫爪的 `paw.json` 和 PNG 放进 `Contents/Resources/Themes`，生成图标并做 ad-hoc 签名），产物是 `build/PawCursor.app` 和 `build/PawCursor-mac.zip`：

```sh
mac/script/build-app.sh
```

## 命令行

在登录用户的 macOS 图形会话中运行：

```sh
mac/.build/debug/paw-cursor validate <主题目录>
mac/.build/debug/paw-cursor apply <主题目录> [--scale <0.5~1.0>]
mac/.build/debug/paw-cursor status [--detail]
mac/.build/debug/paw-cursor restore
mac/.build/debug/paw-cursor smoke-test <主题目录> [--scale <0.5~1.0>]
```

`validate` 只读校验 `paw.json` 和 PNG；`apply` 换上后要自己运行 `restore`；`smoke-test` 会换上、立即写回原图并逐个复核。`--scale` 默认 `1.0`，只接受 `0.5～1.0` 内的有限数字。

## 偏好与数据

- 偏好保存在应用 `UserDefaults`（bundle id `org.pawcursor.app`）：已选猫爪、缩放、退出时保留、外观、语言、更新通道。
- `~/Library/Application Support/PawCursor/cursor-session.plist`：原始系统光标备份与当前会话。
- `~/Library/Application Support/PawCursor/paws/`：自定义猫爪目录，放入 `paw.json` + PNG 的文件夹（也可以直接把 `paw.json` 放在该目录），重新打开小视窗即可看到。
- 测试时可用环境变量 `PAW_CURSOR_SUPPORT_DIR` 把数据目录指到临时目录。

## 原理与限制

- macOS 没有公开接口替换整台电脑的鼠标，应用通过 WindowServer 私有接口注册系统光标；因此不能上 Mac App Store，只能在 GitHub 发布。
- 注册只在本次登录有效；应用常驻菜单栏，在显示器变化、睡眠唤醒、切换用户后重新注册。
- macOS 大版本更新后系统可能新增光标名称，需要跟着适配。
- 个别 App 用私有自绘 `NSCursor`（例如 `Terminal.app` 文本区），会继续显示自带光标。
- 当前版本没有开发者签名和公证，首次打开被拦截时，到「系统设置 → 隐私与安全性」点「仍要打开」。

## 出处

注册接口和箭头别名处理参考 [kgoh 的 capeapply](https://github.com/tonsky/macos-cursors-comic-book/blob/main/launchagent/capeapply.m)（MIT）。读回接口 ABI 参考 [CGSInternal](https://github.com/NUIKit/CGSInternal/blob/master/CGSCursor.h)，光标标识符和浏览器别名参考 [nixcursor](https://code.cuddles.rs/lain/nixcursor/src/ids.rs)。
