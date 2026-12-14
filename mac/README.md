# Paw Cursor · Mac 菜单栏应用与命令行

需要 macOS 14+ 和 Swift 6。在仓库根目录运行：

```sh
swift build --disable-sandbox --package-path mac --scratch-path .run/mac-app/build
.run/mac-app/build/debug/paw-cursor validate art/orange
swift test --disable-sandbox --package-path mac --scratch-path .run/mac-app/build
```

如果会话无法写入默认的 Swift 模块缓存，可在同一个终端先运行：

```sh
export CLANG_MODULE_CACHE_PATH="$PWD/.run/mac-app/module-cache"
```

## 菜单栏小应用

一条命令打包、签名并生成压缩包（按推荐顺序打入 `art/` 下全部 8 套内置猫爪，
每套只带 `paw.json` 和 PNG；压缩包超过 12 MB 会报错）：

```sh
mac/script/build-app.sh
open build/PawCursor.app
```

`build/PawCursor.app` 常驻菜单栏。点开图标可以：

- 选猫爪（内置橘猫爪、黑猫爪、三花爪、奶牛猫爪、蓝白手套爪、白猫粉爪、银虎斑爪、暹罗爪，
  按推荐顺序展示，当前选中的打勾）；选中的猫爪会记住，下次打开应用自动换上。
- 「还原系统鼠标」立即恢复系统鼠标，并清除已选猫爪。
- 「开机时启动」开关（`SMAppService.mainApp` 注册当前应用）。
- 「退出」立即还原系统鼠标。

猫爪列表来自应用内置主题和 `~/Library/Application Support/PawCursor/paws/`：
把一套 `paw.json` + PNG 的文件夹放进该目录（也可以直接把 `paw.json` 放在该目录），
重新打开菜单就会多一个选项。应用自动换上后还会在显示器变化、睡眠唤醒、
切换用户回来时重新注册；换上前备份的原始光标保存在
`~/Library/Application Support/PawCursor/cursor-session.plist`。

开发或测试时可用环境变量 `PAW_CURSOR_SUPPORT_DIR` 把上述目录指到临时目录，
避免碰设计师的真实配置。

## 命令行

`validate` 只读 `paw.json` 和 PNG，支持全部 22 种状态（12 种基础 + 10 种可选补充，
含 `wait` 多帧动画）：
`arrow`、`link`、`text`、`wait`、`grab-open`、`grab-closed`、`resize-ew`、`resize-ns`、
`resize-nwse`、`resize-nesw`、`not-allowed`、`crosshair`；补充状态为 `copy`、`make-alias`、
`context-menu`、`help`、`zoom-in`、`zoom-out`、`text-vertical`、`screenshot-selection`、
`screenshot-window`、`poof`，主题未提供时按语义回退到对应基础状态。主题必须至少包含 `arrow`
和 `link`；包含其他状态时会一并换上。点击点以 32 × 32 pt 画布左上角为原点，时长单位为秒。
每种状态至少有一个受支持的分辨率。动画在每个提供的分辨率下从 `-01` 开始连续编号。

在登录用户的 macOS 图形会话中，从仓库根目录依次执行：

```sh
.run/mac-app/build/debug/paw-cursor status
.run/mac-app/build/debug/paw-cursor smoke-test art/placeholder
.run/mac-app/build/debug/paw-cursor status
```

`status` 只读 WindowServer，输出会按除隐藏 `Empty` 外的全部 54 个系统光标槽位报告系统默认、本程序的图、保存的原图
或无法识别的状态。`smoke-test` 先把原图、热点、帧数和尺寸写入
`.run/mac-spike/cursor-session.plist`，换上后立即写回原图并逐个复核；即使某项写回失败，
其余项也会继续。

需要手动使用时，在图形会话中依次执行 `apply` 和 `restore`。换上后请保留当前仓库下的
原图备份。若旧版留下已知的占位图且没有备份，macOS 27 上的 `restore` 会从 SkyLight 的
只读系统资源为每个箭头别名单独取原图和热点，其余光标从
`HIServices/Resources/cursors/<目录>/`（含 `macos27/` 覆写目录）读取原始 PDF/PNG 与帧信息；
`com.apple.cursor.6` 复用系统 Arrow 原图，`counting*` 多帧动画按帧条带还原。
已经没有覆盖的名称只读回复核。

```sh
.run/mac-app/build/debug/paw-cursor apply art/orange
.run/mac-app/build/debug/paw-cursor restore
```

占位 PNG 来自友宠项目的 `hand-hover.png` 与 `hand-poke.png`。注册使用的 WindowServer
接口和箭头别名处理参考 [kgoh 的 capeapply](https://github.com/tonsky/macos-cursors-comic-book/blob/main/launchagent/capeapply.m)（MIT）。读回接口的 ABI 参考 [CGSInternal](https://github.com/NUIKit/CGSInternal/blob/master/CGSCursor.h)。光标标识符和浏览器别名参考 [nixcursor](https://code.cuddles.rs/lain/nixcursor/src/ids.rs) 的标识符表。
