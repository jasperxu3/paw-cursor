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
每套只带 `paw.json` 和 PNG；同时生成纯浅白底 `#FFFFFF` 扁平彩色橘猫爪
`AppIcon.icns`（macOS 14/15 回退）并打入 `Contents/Resources/`；同时用 `PawCursorIconGen`
导出透明猫爪图层，组装成 Icon Composer `.icon` 文档（纯白实色底 + 猫爪层，关闭玻璃高光/半透明/投影），
由 `xcrun actool` 编译成 `Assets.car`，Info.plist 加 `CFBundleIconName=AppIcon`，让 macOS 26+ 不再给图标套灰色外框
（`actool` 不可用或编译失败时只警告并保留 icns）。更新显示名 `Paw Cursor` 与版本
`1.4.0`，并运行 `codesign --verify --deep --strict`；`build/PawCursor-mac.zip` 上限 16 MiB，超过会报错）：

```sh
mac/script/build-app.sh
open build/PawCursor.app
```

`build/PawCursor.app` 常驻菜单栏。状态栏使用方案 3 猫爪剪影模板图标：启用猫爪时为实心轮廓加 3 条
透明负空间镂空趾缝，系统鼠标时为空心轮廓描边，自动适配系统浅/深菜单栏。**左键**展开/收起小视窗，
**右键**弹出原生菜单（打开小视窗 / 还原系统鼠标 / 退出应用）。

小视窗约 `330 pt` 宽，采用柔白软陶 × Clerk Mosaic 双层结构；主页与设置页切换时顶栏、中区和底栏
高度严格锁定不抖动，设置页在同高区域内平滑滚动：

- **顶栏（无 Logo）**：第一行固定 `Paw Cursor`，第二行主页显示绿/灰点与「全局猫爪已开启 / 系统原生鼠标」，
  设置页显示「通用设置 / General Settings」；右侧「还原系统鼠标 / Restore System」在已还原时柔和禁用并显示
  「已是系统鼠标 / System Active」，只要仍有活跃会话就始终可点。
- **主页**：实时预览舞台卡左上显示当前猫爪名，右上显示形态与尺寸；启用猫爪时按非透明像素包围盒
  （`alpha > 8`）真实视觉重心平移居中，保留 `link` 相对 `arrow` 的原始缩小比例并随滑块等比缩放，
  支持 6 态微胶囊（默认 / 链接 / 文字 / 抓取 / 等待 / 禁用）；系统鼠标时固定展示视觉居中的 Apple
  图标，6 态灰显不可点。4×2 猫爪卡片网格按推荐顺序展示 8 套内置猫爪（橘猫爪、黑猫爪、三花爪、
  奶牛猫爪、蓝白手套爪、白猫粉爪、银虎斑爪、暹罗爪）及自定义猫爪，选中项暖杏选框加勾选角标，点击立即
  换上并刷新屏幕，还原系统后全部取消选中。指针尺寸滑块范围 `0.5× ～ 1.0×`（`16...32 pt` 整数步进，
  默认 `1.0×`），右上可一键复位 `1.0×`；拖动时圆点上方跟随弹出 Popper 气泡（如 `0.75× · 24 pt`），
  松手淡出，150 ms 防抖后套用；系统鼠标态下拖滑块只保存倍率与预览，绝不换肤。
- **设置页**：开机自动启动（`SMAppService.mainApp`）、退出时保留猫爪（默认开，副文案提示 Mac 重启保持需开自启）、
  外观（浅色模式 / 暗色模式即时切换 `preferredColorScheme` 与暖炭暗色色板）、语言（中文 / English 即时刷新
  全页与 8 套猫爪中英文名）、自定义猫爪目录（显示实际路径，一键创建并打开文件夹）、更新通道（稳定版 / 测试版
  及副说明）、问题反馈（`jasperxu3@gmail.com`，邮件反馈唤起 `mailto:`，复制邮箱写剪贴板并轻提示），
  最底部居中显示纯白底扁平彩色 Logo、「Paw Cursor」「by Meowhile」与版本号 `v1.4.0`。
- **底栏**：左下低调「退出应用 / Quit App」；右下为「设置」按钮（主页齿轮 +「设置 / Settings」，进入设置后同位置切为 `chevron.left` +「返回 / Back」并呈激活态，再点回到主页），
  **仅当检测到可用新版本时才显示**「软件更新」图标按钮（hover 提示「软件更新 / Check Updates」，点击异步
  检查 GitHub Releases，按更新通道过滤 `prerelease` 并严格比较 `vX.Y.Z`；有新版打开下载页，无新版或断网
  在顶部轻提示）。应用启动后及切换更新通道时会在后台静默检查一次，无更新或失败不弹提示，仅在有新版本时
  点亮更新图标。
- **状态逻辑**：退出时保留开启时退出不删磁盘原始备份，重开直接接管高亮当前猫爪；关闭时按方案 A 先还原
  系统鼠标并清空已选猫爪与会话再退出。Mac 重启后若桌面已复位为系统原生指针，重开应用会用真实系统指针
  刷新原图备份后再安全套回上次猫爪，绝不污染备份。处于系统鼠标态时修改开关、外观、语言或滑块只保存偏好，
  不会意外套回猫爪。
- **原生 24 帧等待光标**：`CursorTheme.maxFrameCount = 24` 对应 macOS 单条动画光标的真实硬上限。8 套
  内置皮肤各自拥有本猫专属的 24 帧单猫踩印 `wait` 循环（每帧 `0.052 s`，共一圈 `1.25 s`），完整加载
  `@1x/@2x/@5x/@10x` 四档（`@10x` 竖拼高 `320×24 = 7680 px` ≤ 24576 px），`paw-cursor validate`
  始终校验全部四档（25 帧直接被拒绝）。换上时一次性原生注册完整 24 帧，退出 App 后由系统自身照常循环：
  App 常驻不持有整套 `CursorTheme` 大图、无后台轮换定时器、无 App Nap activity、0 后台 IPC；小视窗关闭
  仍释放预览解码缓存。预览舞台选择「等待」时按当前选中皮肤的 `paw.json`（24 帧、52 ms/帧）循环播放
  本猫等待动画，选哪只猫看哪只猫踩印。系统唤醒/显示器变化/用户切换保留合并后重套逻辑；退出保留策略
  不变。还原时若备份的系统原生光标超过 24 帧（如 macOS 27 的 30 帧 `com.apple.coregraphics.Wait`），
  会自动从原竖拼条带均匀抽帧到 24 帧（保留各倍率原像素，帧时长按 `oldDuration × oldFrames / 24` 等比
  拉长，保持一圈总时长一致），并用实际写入的 24 帧签名做读回复核；还原报错只拼接失败槽位，兼容旧版
  含 `themeSegments` 的会话 plist，点击「还原系统鼠标」一次成功后清空会话。
- **提示与字体**：换肤、缩放、还原、更新检查或开机错误优先显示在顶部轻提示条；复制邮箱、还原确认等用底部
  轻提示。字体优先匹配系统已装 `Red Hat Display / Red Hat Text / Red Hat Mono` 与 `OPPO Sans`，否则回退
  `SF Pro / PingFang SC`（不把非开源大字库放进仓库）。

猫爪列表来自应用内置主题和 `~/Library/Application Support/PawCursor/paws/`：
把一套 `paw.json` + PNG 的文件夹放进该目录（也可以直接把 `paw.json` 放在该目录），
重新打开小视窗就会多一个选项。应用自动换上后还会在显示器变化、睡眠唤醒、
切换用户回来时合并 150 ms 内的通知并重新注册；换上前备份的原始光标保存在
  `~/Library/Application Support/PawCursor/cursor-session.plist`。换肤时用 `autoreleasepool`
包裹且不常驻大图，小视窗关闭时释放 SwiftUI 视图树与 24 帧 `wait` 预览解码缓存（下次打开懒加载），
保持轻量。

替换作用于调用 macOS 系统光标的应用（浏览器、Finder、备忘录等）；个别使用应用私有自绘
`NSCursor` 图片的区域（例如 macOS 自带「终端」`Terminal.app` 文本区自带 `IBeamCursor_*.tiff`）
绕过系统光标表，仍会显示应用自带光标，属 macOS 系统边界。

开发或测试时可用环境变量 `PAW_CURSOR_SUPPORT_DIR` 把上述目录指到临时目录，
避免碰设计师的真实配置。

## 命令行

`validate` 只读 `paw.json` 和 PNG，支持全部 22 种状态（12 种基础 + 10 种可选补充，
含 `wait` 24 帧多帧动画的四档倍率 `@1x/@2x/@5x/@10x`，全量加载校验，25 帧会被拒绝）：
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
.run/mac-app/build/debug/paw-cursor apply art/orange --scale 0.75
.run/mac-app/build/debug/paw-cursor smoke-test art/orange --scale 0.5
.run/mac-app/build/debug/paw-cursor restore
```

`apply` 和 `smoke-test` 支持可选 `--scale <0.5~1.0>`（可放在主题目录前或后），不传默认 `1.0`；
非数字、`NaN`/`inf` 或越界会报错并非零退出，不会静默钳位。
`apply`/`smoke-test` 原生注册完整 24 帧动画并读回校验。还原超过 24 帧的系统原生备份光标时会自动均匀
抽帧到 24 帧并等比拉长帧时长，以实际写入的 24 帧签名复核；报错仅列出失败槽位。

占位 PNG 来自友宠项目的 `hand-hover.png` 与 `hand-poke.png`。注册使用的 WindowServer
接口和箭头别名处理参考 [kgoh 的 capeapply](https://github.com/tonsky/macos-cursors-comic-book/blob/main/launchagent/capeapply.m)（MIT）。读回接口的 ABI 参考 [CGSInternal](https://github.com/NUIKit/CGSInternal/blob/master/CGSCursor.h)。光标标识符和浏览器别名参考 [nixcursor](https://code.cuddles.rs/lain/nixcursor/src/ids.rs) 的标识符表。
