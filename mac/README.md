# Paw Cursor · Mac 命令行打样

需要 macOS 14+ 和 Swift 6。在仓库根目录运行：

```sh
swift build --disable-sandbox --package-path mac --scratch-path .run/mac-spike/build
.run/mac-spike/build/debug/paw-cursor validate art/placeholder
swift test --disable-sandbox --package-path mac --scratch-path .run/mac-spike/build
```

如果会话无法写入默认的 Swift 模块缓存，可在同一个终端先运行：

```sh
export CLANG_MODULE_CACHE_PATH="$PWD/.run/mac-spike/module-cache"
```

`validate` 只读 `paw.json` 和 PNG。打样主题包含 `arrow` 和 `link`。清单示例见 `art/placeholder/paw.json`，点击点以 32 × 32 pt 画布左上角为原点，时长单位为秒。每种状态至少有一个受支持的分辨率。动画在每个提供的分辨率下从 `-01` 开始连续编号。

在登录用户的 macOS 图形会话中，从仓库根目录依次执行：

```sh
.run/mac-spike/build/debug/paw-cursor status
.run/mac-spike/build/debug/paw-cursor smoke-test art/placeholder
.run/mac-spike/build/debug/paw-cursor status
```

`status` 只读 WindowServer。输出会按箭头别名和链接手报告系统默认、本程序的图、保存的原图或无法识别的状态。

`smoke-test` 先把原图、热点、帧数和尺寸写入 `.run/mac-spike/cursor-session.plist`。可读取的光标按 WindowServer 实际数据备份；系统没有注册覆盖时使用对应 AppKit 原图。原图无法取得时，换上会在注册前停止。换上后立即写回原图，逐个报告读回复核；即使某项写回失败，其余项也会继续。

需要手动使用时，在图形会话中依次执行 `apply` 和 `restore`。换上后请保留当前仓库下的原图备份。若旧版留下已知的占位图且没有备份，macOS 27 上的 `restore` 会从 SkyLight 的只读系统资源为每个箭头别名单独取原图和热点。已经没有覆盖的名称只读回复核。

```sh
.run/mac-spike/build/debug/paw-cursor apply art/placeholder
.run/mac-spike/build/debug/paw-cursor restore
```

占位 PNG 来自友宠项目的 `hand-hover.png` 与 `hand-poke.png`。注册使用的 WindowServer 接口和箭头别名处理参考 [kgoh 的 capeapply](https://github.com/tonsky/macos-cursors-comic-book/blob/main/launchagent/capeapply.m)（MIT）。读回接口的 ABI 参考 [CGSInternal](https://github.com/NUIKit/CGSInternal/blob/master/CGSCursor.h)。
