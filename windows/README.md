# PawCursor for Windows（切片 2：核心引擎 + CLI + 托盘小视窗）

Windows 10/11 x64 的 Rust 原生实现（不依赖 Electron/WebView2/.NET，绿色免安装单文件 `PawCursor.exe`）。技术决定见 [决定 0002](../docs/decisions/0002-windows-rust-native.md)，完整方案见 [Windows 版方案](../docs/plans/windows-v1.md)，UI/交互/图标/双语规范见 [UI 与交互定稿规范](../docs/plans/ui-redesign-v1.md)。

## 目录

| 路径 | 内容 |
|---|---|
| `crates/paw-cursor-core` | 纯 Rust 核心库：嵌入 8 套猫爪的 12 个 Windows 状态（静态 11 种 `@5x` 约 0.22 MiB + 各皮肤自己的 24 帧 64×64 `@2x` `wait` 共约 0.75 MiB，图片合计约 0.97 MiB（连同 8 份 `paw.json` 清单共约 0.99 MiB ≤ 1 MiB）；帧时长与热点读各自 `paw.json` 的 `wait` 配置）、自定义 `paw.json + PNG` 目录、`0.5×～1.0×` 缩放与透明画布渲染、32-bit BGRA DIB `.cur`/`.ani` 编码与自检、17 槽位映射与防污染备份/还原、偏好配置（含外观/语言/更新通道）、8 格状态规则、双语字典、语义化版本通道比较、预览图 `alpha > 8` 光学居中与轻量解码、`.ico`/图标 DIB 编码 |
| `crates/paw-cursor-cli` | `paw-cursor-cli` 命令行工具（`list` / `validate` / `export` / `apply` / `restore` / `status`） |
| `crates/paw-cursor-app` | `PawCursor.exe` 托盘小视窗（Win32 + GDI+ + 系统 WinHTTP，无 `image`/高层 `windows`/WebView2/重型 HTTP crate；`build.rs` 编译期生成纯白底扁平彩色猫爪多尺寸 `.ico`、Per-Monitor V2 清单与 `.rc` 资源） |
| `../.github/workflows/windows-build.yml` | `windows-latest` CI：单测、依赖红线检查、Release 构建 CLI 与 `PawCursor.exe`、8 套皮肤校验导出、打包 `PawCursor-windows-x64.zip` 并硬断言 **≤ 3 MB**、上传 Artifact |
| `../.github/workflows/windows-smoke.yml` | 云端换肤冒烟 CI（脚本在 `../.github/scripts/windows-smoke/`）：push 到 `smoke/**` 或手动触发，`windows-2022`/`windows-2025` 矩阵依次换上橘猫爪、校验 17 槽位与光标指纹变化、启动托盘应用 8 秒确认存活、还原系统鼠标并生成上传报告 |

## 桌面功能（PawCursor.exe）

- **托盘图标（彩色橘猫爪）**：内嵌橘猫爪 `arrow@10x.png`，按 `GetSystemMetrics(SM_CXSMICON)`（常见 `16/20/24/32 px`）从最大图高质量缩小、按非透明像素包围盒居中且四周约留 `1 px`；启用猫爪＝彩色橘猫爪（不随所选皮肤变），系统鼠标＝同一只猫爪去色成灰并约 60% 不透明；DPI 变化或 `TaskbarCreated` 重建时按新尺寸重生成并释放旧 `HICON`。
- **单实例与托盘宿主**：`Local\PawCursorSingleInstance` Named Mutex；二次启动调用 `AllowSetForegroundWindow(existing_pid)` 后发自定义消息唤起小视窗。宿主窗口为不可见顶层 `WS_POPUP | WS_EX_TOOLWINDOW`（非 `HWND_MESSAGE`），监听 `TaskbarCreated` 在 Explorer 重启后自动重建图标；开机自启时若 Explorer 尚未就绪导致 `NIM_ADD` 失败，会每 2 秒重试、最多 30 次（约 60 秒），成功后才弹首次托盘通知。
- **托盘交互**：左键展开/收起；右键原生菜单「打开小视窗 / 还原系统鼠标 / 退出应用」严格配 `SetForegroundWindow` + `PostMessageW(WM_NULL)`。失焦 `WM_ACTIVATE(WA_INACTIVE)` 自动隐藏并带 ~200 ms 防反跳；按 `Esc` 收起。首次成功添加托盘图标后用 `NIM_MODIFY` + `NIF_INFO` 弹一次系统通知（中英双语，`config.json` 持久化 `tray_hint_shown`）。弹窗用 `Shell_NotifyIconGetRect` + `MonitorFromPoint` + `GetDpiForMonitor` + `rcWork` 钳位，关闭后释放预览缓存与双缓冲位图。
- **柔白/暖炭暗色小视窗（GDI+ 抗锯齿 + 每像素透明分层窗口）**：逻辑宽 `330 px`、总高 `570 px`，主页↔设置页顶栏/中区/底栏严格锁定 0px 抖动；采用 `WS_EX_LAYERED` + `UpdateLayeredWindow` 的 32 位预乘 alpha DIB，圆角半径沿用旧 `CreateRoundRectRgn` 的 `48 × scale` 椭圆直径（即 24 逻辑 px 半径）并用 SDF 抗锯齿合成；位图内自绘 12 层柔和下偏阴影（边距 16 逻辑 px，不改变卡片可见位置，卡片仍贴托盘并钳在 `rcWork`），去掉窗口区域后角外全透明像素可点穿；阴影底图用浮点预乘 BGRA 一次算好，仅尺寸/DPI/边距/浅深色模式变化时重算，每帧仅 memcpy + 合成卡片；卡片与分层位图按尺寸/DPI 缓存复用，不在每次重绘重新分配；所有重绘经 `PostMessageW` 自定义消息合并（同一时刻最多排一条）后直接 `UpdateLayeredWindow`，`WM_PAINT` 仅作兜底。顶栏两行无 Logo + 右上还原按钮（活跃会话期间即使自定义目录被删也可点）；实时预览舞台按 `alpha > 8` 像素包围盒光学居中（保留 `link` 相对 `arrow` 真实缩小比例），支持 6 态微胶囊、系统鼠标态固定居中 Windows 四格图标且 6 态灰显；4×2 猫爪卡片网格；滑块跟随 Popper 气泡（`0.75× · 24 pt`）；底栏左侧留空，右下为更新图标按钮（按需显示，与设置按钮保持 `10px` 间距，带暖杏红点，hover 浮出「软件更新 / Check Updates」，点击直接打开下载页）与设置按钮（主页为齿轮「设置 / Settings」，设置页同一位置切为 `chevron.left`「返回 / Back」并沿用激活态样式）。
- **设置页（固定同高、滚轮/拖动纵向滚动）**：开机自启（`HKCU\...\Run\PawCursor` 严格双引号包裹路径，打开面板时自动同步移动后的 exe 路径；读取时 Run 键或值不存在视为未开启且不记 error 日志）、退出时保留（默认开；关闭则退出/注销前还原并清空选择）、外观浅/暗、中/English 实时切换、自定义目录（先 `create_dir_all` 再打开资源管理器）、稳定版/测试版通道、问题反馈 `jasperxu3@gmail.com`（邮件/复制邮箱）、最底部居中纯白底彩色 App Logo + `Paw Cursor` + `by Meowhile` + 版本号；品牌名片上方居中为 Windows 专属「退出应用 / Quit App」次级文字按钮（复用原底栏退出样式，与上方分组和下方名片复用 24px 分组间距）。
- **后台串行执行与并发防护**：所有 `.cur`/`.ani` 写入、注册表（光标 17 槽位 + Run 键）与 `SystemParametersInfoW(SPI_SETCURSORS, 0, NULL, 0)`（`fWinIni=0`，成功后再用 `SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, SPI_SETCURSORS, …, 1000 ms)` 尽力广播，广播失败忽略；2026-12 在 GitHub Actions Windows Server 2022/2025 云端实测 `SPIF_UPDATEINIFILE` 对 `SPI_SETCURSORS` 会返回 FALSE 且 `GetLastError` 为 0，而 `fWinIni=0` 返回 TRUE 且光标确实生效，注册表已由程序写好）都在单一后台线程按递增 `op_gen` 执行；写注册表前先对 12 个导出文件做 `LoadImageW(IMAGE_CURSOR)` 预检，失败即中止且不写注册表；`SPI_SETCURSORS` 返回 FALSE 时才改用槽位 `LoadImageW` + `SetSystemCursor(hcur, OCR_*)` 后备，所有有文件可加载的槽位成功即算刷新成功（restore 时空槽位且无系统默认文件如 IBeam/crosshair 记 warning 跳过，不算失败），只要有一个槽位失败就回滚；每次 apply/restore 与失败步骤写入 `%LOCALAPPDATA%\PawCursor\logs\paw-cursor.log`（超 256 KB 轮转为 `.1`）。写注册表前复核 `op_gen` 未过期。滑块 150 ms 防抖；切换/还原/退出立即取消待执行防抖；`WM_QUERYENDSESSION`/`WM_ENDSESSION` 在关闭保留时递增 `op_gen` 等事务结束再还原。禁用 `std::fs::canonicalize()` 的 `\\?\` 路径。
- **自定义猫爪热加载**：每次展开小视窗重扫 `%LOCALAPPDATA%\PawCursor\Themes\`；损坏目录跳过，不影响内置 8 套与当前会话。

> **Mac / Windows 等待动画（同一套定稿）**：每套皮肤只放自家那只猫，24 帧循环，每帧 52 ms（Mac 四档倍率原生循环；Windows 在内置 `paw-cursor-core/build.rs` 编译期为每套皮肤嵌入自己的 24 帧 64×64 `@2x` 等待帧，帧时长与热点读本皮肤 `paw.json` 的 `wait` 配置，`wait.ani` 存 3 jiffies ≈ 50 ms/帧、一圈约 1.2 s，Wait 与 AppStarting 共用该文件，内置资源总计仍 ≤ 1 MiB）。

## 数据目录与配置

Windows 下的数据目录为 `%LOCALAPPDATA%\PawCursor\`：

- `backup.json`：首次换肤时对原注册表 `Scheme Source`、`(Default)` 与 17 槽位的完整快照（活跃会话期间不覆写原快照字段）；
- `config.json`：`selected_theme_id`、`cursor_scale`（默认 `1.0`）、`keep_cursor_on_quit`（默认 `true`）、`appearance_mode`（`light`/`dark`，默认 `light`）、`language`（`zh`/`en`，默认 `zh`）、`update_channel`（`stable`/`beta`，默认 `stable`）、`tray_hint_shown`（首次托盘系统通知是否已弹，默认 `false`，`serde(default)` 兼容旧配置）；旧版配置缺少新字段时自动取默认值；
- `Active\gen-<unix_ms>-<pid>-<seq>\`：本次生成的 12 个 `.cur`/`.ani` 文件；
- `logs\paw-cursor.log`：apply/restore 起止与失败诊断日志（追加写，超过 256 KiB 轮转为 `paw-cursor.log.1`，只保留一份旧文件；日志写入失败会被忽略，不影响主流程）；
- `Themes\<dir>\`：自定义猫爪目录（`paw.json + PNG`，最低要求 `paw.json` 有效且包含 `arrow` 与可用 PNG，其余 11 种缺失时回退 `arrow`）。

## 命令行用法

```powershell
# 列出 8 套内置猫爪及 %LOCALAPPDATA%\PawCursor\Themes 下的自定义猫爪
paw-cursor-cli.exe list
# 校验任意皮肤目录（art/orange、art/placeholder 或自定义目录）
paw-cursor-cli.exe validate art\orange
paw-cursor-cli.exe validate art\placeholder
# 导出 12 个 .cur/.ani（自动 verify_cur/verify_ani 自检）
paw-cursor-cli.exe export orange --scale 0.75 --out out-orange
# 换上猫爪 / 查看状态 / 精准还原系统光标（仅 Windows 真机修改系统状态）
paw-cursor-cli.exe apply orange --scale 0.75
paw-cursor-cli.exe status
paw-cursor-cli.exe restore
```

`--scale` 只接受 `0.5 … 1.0` 内的有限数字；`apply`/`restore` 在非 Windows 平台返回明确提示且不修改任何系统状态。实机换肤后请务必 `restore`；`PawCursor.exe` 与 CLI 共享同一份 `backup.json` / `config.json` / `Active/` 契约。

> **Windows SmartScreen**：首版不做代码签名，首次下载运行 `PawCursor.exe` 或 `paw-cursor-cli.exe` 时可能提示「Windows 已保护你的电脑」，点「更多信息 → 仍要运行」即可。程序免管理员权限，无 UAC 弹窗、无控制台黑框。
>
> **智能应用控制**：若 Windows 11 开启了「智能应用控制」（Windows 安全中心 → 应用和浏览器控制 → 智能应用控制），未签名的 `PawCursor.exe` 会被直接阻止运行；请先将它设为「关闭」后再运行。

## 本地验证与 CI

在仓库根目录运行（macOS / Linux 可跑跨平台核心与纯 UI 逻辑单测；本机 Rust 位于 `~/.cargo/bin`）：

```bash
export PATH="$HOME/.cargo/bin:$PATH"
export CARGO_TARGET_DIR="$PWD/.run/windows-core-cli/target"

# 全 workspace 单测（核心 + CLI + App 纯 UI/布局/色板/托盘图标/重试逻辑；共 148 项）
cargo test --manifest-path windows/Cargo.toml --workspace

# Windows 目标静态检查（验证全部 Win32 / GDI+ / WinHTTP 代码与 windows-sys features）
cargo check --manifest-path windows/Cargo.toml --workspace --all-targets --target x86_64-pc-windows-msvc

# 检查依赖树红线（应无 image / 高层 windows / WebView2 / 重型 HTTP crate）
cargo tree --manifest-path windows/Cargo.toml --workspace --target x86_64-pc-windows-msvc
```

单测只使用内存 `MockRegistry` / 临时目录 / 纯函数，不读写真实注册表、不开机启动项、不联网；Windows 加载测试只调用 `LoadImageW`/`GetIconInfo`。`PawCursor.exe` 的 GitHub Releases 检查由后台线程发起 WinHTTP 请求：启动后静默检查一次、切换更新通道时静默重查一次，用户点击设置页「检查更新」时手动检查；静默模式下无更新或失败不弹提示，只有确认有可用新版本时才通知主线程显示更新图标。

GitHub Actions 流水线 `.github/workflows/windows-build.yml` 在 `push` 到 `wip/**`/`dev`/`main`、`pull_request` 与 `workflow_dispatch` 时触发，`windows-latest` 上依次执行：

1. `cargo test --manifest-path windows/Cargo.toml --workspace`；
2. 依赖红线检查；
3. `cargo build --release -p paw-cursor-cli -p paw-cursor-app`；
4. `paw-cursor-cli.exe validate art/placeholder`、校验并导出全部 8 套内置猫爪（`0.5` / `0.75` / `1.0` 三档）；
5. 打包 `PawCursor-windows-x64.zip`（含 `PawCursor.exe` 与 `README.txt`），硬断言 zip **≤ 3 MB（3,145,728 字节）**；
6. 上传 `PawCursor-windows-x64`（zip + `PawCursor.exe`）与 `paw-cursor-cli` Artifact 供真机下载。

云端换肤冒烟流水线 `.github/workflows/windows-smoke.yml`（脚本在 `.github/scripts/windows-smoke/`）在 push 到 `smoke/**` 或手动 `workflow_dispatch` 时触发，`windows-2022`/`windows-2025` 矩阵依次执行：记录环境 → 换上橘猫爪 → 校验 17 槽位与光标指纹变化 → 启动 `PawCursor.exe` 8 秒确认存活 → 还原系统鼠标 → 生成并上传报告。

## Windows 10/11 真机验收清单

从 CI Artifact 下载 `PawCursor-windows-x64.zip`（或 `PawCursor.exe`）与 `paw-cursor-cli.exe`，在 Windows 10/11 x64 上以普通用户（非管理员）运行：

> **独立桌面自动化验收提示**：使用 WorkBuddy 等 Computer Use 工具在「独立桌面」做自动化验收时，工具要求 Windows 账户设有登录密码，否则无法开启独立桌面；且独立桌面里 `SPI_SETCURSORS` 广播可能失败、截图只能拍到动画光标首帧，这类结论需在主桌面复核。

### 切片 1 · 命令行
- [ ] `paw-cursor-cli.exe list` 按推荐顺序列出 8 套内置猫爪（`orange`、`black`、`calico`、`tuxedo`、`blue-white`、`white`、`silver-tabby`、`siamese`）；放入自定义目录后能列出，损坏目录被跳过并提示。
- [ ] `validate art\orange` 与 `validate art\placeholder` 成功；`export` 全部 8 套在 `0.5/0.75/1.0` 均产出 11 个 `.cur` + `wait.ani`。
- [ ] `apply orange --scale 1.0` 后鼠标立即变为橘猫爪，17 槽位对应光标全部生效、热点准确；`status` 显示活跃猫爪、倍率、备份状态与生成目录。
- [ ] 依次 `apply` 其余 7 套与 `0.5/0.75/1.0` 三档：大小变化明显、边缘清晰无黑边；多次 `apply` 不覆写 `backup.json` 原快照。
- [ ] 150% 与 200% 高 DPI 下 `wait`/`AppStarting` 使用本皮肤自家猫 24 帧（每帧 52 ms，ANI 3 jiffies ≈ 50 ms）流畅不糊；`apply` 后重启电脑仍保持猫爪；`restore` 精准还原原方案（含 `REG_EXPAND_SZ` 原始未展开路径与原键名大小写），`Active\gen-*` 清理。
- [ ] 自定义猫爪仅含 `arrow` 时其余状态自动回退；损坏 `paw.json`/缺 `arrow`/损坏 PNG 报错且不破坏当前光标。

### 切片 2 · 托盘小视窗
- [ ] 双击 `PawCursor.exe`：无 UAC 弹窗、无控制台黑框，任务栏右下角出现彩色橘猫爪托盘图标（不随皮肤变化）；还原系统鼠标后同一只猫爪变灰、约 60% 不透明且浅/深任务栏都看得清；首次成功添加托盘图标后弹一次系统通知「猫爪鼠标在这里运行 / 点击猫爪图标打开面板，右键可退出。」，重启后不再弹；重复启动不双开，自动唤起已有实例小视窗且置前。
- [ ] 点击托盘图标左键直接无动画瞬间展开小视窗（无淡入/缩放过渡，首帧分层位图预渲染，`DWMWA_TRANSITIONS_FORCEDISABLED` 禁用 DWM 过渡），再点收起；点击视窗外或按 `Esc` 自动收起；连续点击托盘图标不会瞬间重弹（200 ms 防反跳）。
- [ ] 右键托盘图标弹出原生菜单「打开小视窗 / 还原系统鼠标 / 退出应用」并正常执行；任务管理器结束 `explorer.exe` 并重启后托盘图标自动重建；开机自启且 Explorer 晚于应用就绪时，托盘图标在约 60 秒内自动重试成功出现且通知只在成功后弹一次。
- [ ] 小视窗在高 DPI（100%/150%/200%）下清晰不糊，外框圆角边缘抗锯齿平滑、无硬裁切锯齿；卡片外阴影很淡、略向下、无硬边，阴影边距不改变卡片贴托盘与 `rcWork` 钳位位置，角外全透明像素可点穿；主页↔设置页切换时顶栏/中区/底栏与窗口总高度 0px 抖动；设置页滚轮与鼠标拖动平滑滚动，滑块拖动流畅无每帧大位图重分配卡顿。
- [ ] 预览舞台 6 态（默认/链接/文字/抓取/等待/禁用）切换流畅、光学居中（链接比默认略小且居中）；拖动滑块实时缩放预览并显示 Popper（如 `0.75× · 24 pt`），150 ms 防抖后系统光标生效且不卡顿。
- [ ] 4×2 网格 8 套猫爪名称中英文正确、点击立即全系统生效、选中态暖杏边框+勾选角标；右上「还原系统鼠标」还原后 8 张卡片全部取消选中、按钮变「已是系统鼠标」。
- [ ] 暗色模式（暖炭/暖白高可视）与浅色模式切换即时生效、重启记住；设置页中/English 实时切换全界面与 8 套猫爪名称。
- [ ] 「还原系统鼠标」后拖滑块只保存倍率与预览，不换回猫爪；处于系统鼠标态时拨动开机自启/退出保留/外观/语言/通道只保存偏好，绝不意外套回猫爪。
- [ ] 开机自动启动：开启后注册表 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` 的 `PawCursor` 为双引号包裹路径；把 exe 移到别处再打开小视窗会自动同步；重启登录后静待托盘，保持系统鼠标直到手动选择。关闭开关会删除该键。
- [ ] 退出保留（默认开）：退出应用后任务管理器无残留进程，重启/重开 `PawCursor.exe` 重新接管高亮当前猫爪与还原按钮，且不覆写原始系统备份。
- [ ] 退出保留关闭（方案 A）：退出前先还原系统鼠标并清空选择；重开或开机自启后保持系统鼠标、卡片全不选中；注销/关机（`WM_ENDSESSION`）同样先还原。
- [ ] 自定义目录按钮在 `%LOCALAPPDATA%\PawCursor\Themes\` 不存在时自动创建并打开资源管理器；向其中放入 `paw.json + PNG` 后重新展开小视窗即热加载出现新卡片，删除该自定义目录后右上还原按钮仍可点、不卡死。
- [ ] 删除自定义目录后从备份恢复/还原仍成功；`backup.json` 原快照未被猫爪覆写。
- [ ] Windows 底栏左侧留空、不再有退出按钮；右下角在有可用更新前只显示「设置」按钮，更新图标按钮彻底隐藏且不可点击；进入设置页后同一位置按钮变为 `chevron.left` +「返回 / Back」并呈激活态，点击回到主页；设置页最底部品牌名片上方出现居中「退出应用 / Quit App」次级文字按钮（复用原底栏退出样式与 hover），点击按「退出时保留猫爪」开关退出，旧底栏左下位置不再响应；启动后后台静默检查一次 GitHub Releases，无更新/失败不弹提示，只有确有新版本才出现更新图标（与设置按钮保持 `10px` 间距），hover 浮出「软件更新 / Check Updates」提示，点击可直接打开下载页；切换「稳定版 / 测试版」通道会清除旧更新标记并静默重查；设置页「检查更新」手动检查同样可用，断网时温和提示且不阻塞界面。
- [ ] 问题反馈「邮件反馈」唤起 `mailto:jasperxu3@gmail.com?subject=Paw%20Cursor%20Feedback`，「复制邮箱」复制成功并出现「已复制邮箱」轻提示；设置页底部居中显示纯白底彩色 App Logo + `Paw Cursor` + `by Meowhile` + 版本号。
- [ ] `PawCursor-windows-x64.zip ≤ 3 MB`；`%LOCALAPPDATA%\PawCursor\` 的 `config.json` 向后兼容旧配置；仓库 `cargo test --workspace` 与 CI 全绿。
