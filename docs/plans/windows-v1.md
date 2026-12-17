状态：已确认（2026-12-15，UI 规格以 [UI 与交互定稿规范](ui-redesign-v1.md) 为准）。任务：[Linear YOU-167](https://linear.app/jasperxu3/issue/YOU-167/deepseek-windows-托盘猫爪小应用)（里程碑 ④ Windows 版）。

# Windows 版方案：托盘猫爪小应用（PawCursor for Windows）

## 1. 界面和操作上具体怎么变

用户下载免安装单文件 `PawCursor.exe`（绿色版，附 `PawCursor-windows-x64.zip` ≤ 3 MB），双击即在任务栏右下角系统托盘出现猫爪图标，无需管理员权限（免 UAC 弹窗）、无控制台黑框。重复启动会自动唤起已有实例的小视窗，不双开。

点击托盘图标弹出与 Mac 版体验对齐的紧凑小视窗（宽 330 逻辑像素，支持 Per-Monitor V2 高 DPI 缩放，贴近托盘且不超出目标屏工作区 `rcWork`，点击视窗外或按 Esc 自动收起）：

- **顶部栏**（见 [UI 与交互定稿规范](ui-redesign-v1.md) §4.1）：第一行固定 `Paw Cursor`，第二行主页显示状态副标题「全局猫爪已开启 / 系统原生鼠标」，设置页显示「通用设置」；右侧「还原系统鼠标 / 已是系统鼠标」按钮（只要存在活跃猫爪会话即可点击，即使原自定义皮肤目录被删或退出保留后重开也不会灰掉）。
- **错误轻提示条**：换肤、改大小、还原或开机启动失败时，在视窗顶部展示可关闭的非模态提示条，不弹阻塞模态框抢焦点。
- **4 列猫爪卡片网格**：展示全部 8 套内置猫爪（与 Mac 推荐顺序一致：`orange` 橘猫爪、`black` 黑猫爪、`calico` 三花爪、`tuxedo` 奶牛猫爪、`blue-white` 蓝白手套爪、`white` 白猫粉爪、`silver-tabby` 银虎斑爪、`siamese` 暹罗爪），以及用户自定义目录 `%LOCALAPPDATA%\PawCursor\Themes\` 下的猫爪（每次展开小视窗自动重扫）。每张卡片显示猫爪 `arrow` 缩略图与名称，选中态高亮边框与勾选角标；点击立即换上并全系统即时生效。
- **鼠标大小滑块（`0.5× ～ 1.0×`）**：对应逻辑有效尺寸 `16 px ～ 32 px`（整数步进，默认 `1.0×`），滑块两端标 `0.5×` / `1.0×`，右上为 `1.0×` 复位按钮；拖动时弹出气泡显示倍率与 pt（如 `0.75× · 24 pt`），不显示辅助功能叠加提示。拖动防抖约 150 ms；未选猫爪时也允许调节并持久化。
- **设置页（固定同高、可滚动）**：开机自动启动开关（写用户级 `HKCU\...\Run` 启动项，双引号包裹路径，免提权；若绿色 `.exe` 被移动，打开小视窗时自动同步路径）；「退出时保留猫爪」开关（默认开启；开启退出后 0 MB 后台且重启电脑依然保持猫爪，关闭则退出或系统注销前自动还原系统默认）；外观浅/暗与中/English 实时切换；自定义猫爪目录入口（若不存在先自动创建 `%LOCALAPPDATA%\PawCursor\Themes\`，再打开资源管理器）；更新通道（稳定版/测试版）；问题反馈（`jasperxu3@gmail.com`，邮件反馈/复制邮箱）；最底部品牌名片上方居中为「退出应用 / Quit App」按钮（复用原底栏退出按钮样式）。
- **底部控制栏（左下留空）**：右下仅「设置 / ‹ 返回」按钮（主页齿轮图标 + 设置，设置页同位置切为向左 chevron + 返回/Back）与按需显示的更新图标按钮（hover 提示「软件更新 / Check Updates」）。
- **托盘右键菜单**：提供快捷项「打开小视窗」「还原系统鼠标」「退出应用」。
- **托盘图标与首次通知**：内嵌橘猫爪 `arrow@10x.png`（不随所选皮肤变），按 `SM_CXSMICON`/DPI 高质量缩小并居中；启用猫爪为彩色，还原系统鼠标为去色灰（约 60% 不透明）；首次成功添加托盘图标后用 `NIM_MODIFY`+`NIF_INFO` 弹一次系统通知，`config.json` 持久化 `tray_hint_shown`（旧配置缺字段默认 `false`）。

## 2. 大概怎么做、改哪几块

技术决定见 [决定 0002](../decisions/0002-windows-rust-native.md)。

### 技术栈、体积与依赖边界

采用 **Rust 原生 Win32**，在 `windows/` 下建立 Cargo workspace（不引入 Electron / WebView2 / .NET 运行时，禁用 `image` 默认特性与高层 `windows` crate，仅用轻量 `png` 解码 + 手写高质量下采样 + 锁定主版本的 `windows-sys` 按需 feature；Release 锁定 `opt-level = "z"`, `lto = true`, `codegen-units = 1`, `strip = true`, `panic = "abort"`，稳控 `PawCursor-windows-x64.zip ≤ 3 MB`）：

- `windows/crates/paw-cursor-core`（跨平台纯 Rust 核心库，零 Win32 依赖，macOS / Linux / Windows 均可跑 `cargo test`）：
  - **内置 8 套皮肤裁剪嵌入**：编译期从仓库 `art/<8 套皮肤>/` 只读取 Windows 17 槽位实际用到的 **11 种静态状态**（`arrow`、`help`、`crosshair`、`text`、`not-allowed`、`resize-ns`、`resize-ew`、`resize-nwse`、`resize-nesw`、`grab-open`、`link`，剔除无系统槽位的 `grab-closed` 和其余 9 种 Mac 补充状态），静态状态仅嵌 `@5x`（160 px，合计约 0.22 MiB）；`wait` 则为每套内置皮肤各自嵌入本皮肤的 `wait-01..24@2x.png`（24 帧、尺寸 64×64，帧时长与热点读本皮肤 `paw.json` 的 `wait` 配置，8 套共 192 帧约 0.75 MiB），与 Mac 定稿一致。内置图片资源合计约 **0.97 MiB**（连同 8 份 `paw.json` 清单共约 0.99 MiB，不含 `.svg`），编译期硬校验 ≤ 1 MiB。
  - **自定义皮肤目录**：扫描 `%LOCALAPPDATA%\PawCursor\Themes\<name>\` 下的 `paw.json + PNG`（最低要求：`paw.json` 有效且必含 `arrow` 与可用 PNG；其余 11 种缺失时自动回退 `arrow`，兼容 `art/placeholder`；损坏或缺失 `arrow` 时报错拒绝，不破坏现有光标）。
  - **缩放与清晰渲染（解决 Windows 强行拉伸问题）**：
    - 固定输出标准透明画布：静态 `.cur` 内嵌 `32 / 48 / 64 / 96` px 四档；24 帧 `wait.ani` 每帧内嵌 `32 / 48 / 64` px 三档（覆盖 100% / 150% / 200% DPI，0 字节增加 `.exe` 体积）。
    - 全状态统一 `(0, 0)` 左上角锚点：将原高分 PNG 按 `scale`（`0.5 ～ 1.0`）等比下采样到 `W = round(Canvas * scale)`，绘制在透明画布 `(0, 0)`，热点按 `(round(hot_x / 32 * W), round(hot_y / 32 * W))` 钳位在 `0 .. W - 1` 写入光标头。
  - **纯 Rust 32-bit BGRA DIB 编码器（CUR / ANI）**：
    - 统一编码为与 Windows 原生 `aero_*.cur` / `aero_busy.ani` 一致的 **32-bit 非预乘 BGRA DIB**（`BITMAPINFOHEADER` `biHeight = 2 * canvas`，bottom-up 像素）+ 按 `alpha == 0` 置 `1` 生成的 1-bpp bottom-up（4 字节行对齐）AND mask。
    - `wait.ani` 按标准 RIFF `ACON` 顺序写 `anih`（`cx=0, cy=0, cFrames=24, iDispRate=3, fl=1`；52 ms 量化为 3 jiffies ≈ 50 ms/帧）→ `rate` → `LIST 'fram'`。
  - **17 槽位映射与注册表备份防污染策略（注册表抽象为 Trait，供跨平台内存 Mock 单测）**：
    - 严格复用 `tools/build_assets.py`（`WINDOWS_SCHEME_ROLES`）的 17 个标准 Windows 槽位键（ASCII 大小写不敏感查找，还原保留原大小写）：`Arrow`、`Help`、`AppStarting`、`Wait`、`crosshair`、`IBeam`、`NWPen`、`No`、`SizeNS`、`SizeWE`、`SizeNWSE`、`SizeNESW`、`SizeAll`、`UpArrow`、`Hand`、`Pin`、`Person`。
    - `backup.json` 完整快照：`Scheme Source` 的存在性与 `REG_DWORD` 原值、`(Default)` 方案名，以及 17 槽位各自的「存在性 + 原值类型（`REG_SZ` / `REG_EXPAND_SZ`）+ 未展开原字符串（`RegQueryValueExW` / `RRF_NOEXPAND`）」；同时记录 CLI/GUI 共享的活跃会话元数据（`active`、`active_theme_id`、`active_theme_name`、`active_scale`、`active_gen_dir`）。
    - 写入顺序硬约束：首次换肤必须**先原子落盘 `backup.json`** → 再写新光标路径与 `Scheme Source = 0` → `SPI_SETCURSORS`。活跃会话期间换肤/缩放绝不覆写原始备份；还原时按原值类型精准写回并确认刷新成功后才清除活跃标记。
  - **偏好与状态机**：`%LOCALAPPDATA%\PawCursor\config.json`（`selected_theme_id`、`cursor_scale` 默认 `1.0`、`keep_cursor_on_quit` 默认 `true`、`tray_hint_shown` 默认 `false`）原子写盘；滑块 150 ms 防抖、取消号 `op_gen` 串行化决策、退出保留决策均抽纯逻辑单测。
- `windows/crates/paw-cursor-cli`（命令行工具 `paw-cursor-cli.exe`）：
  - 子命令：`list`、`validate <dir>`、`export <theme> [--scale <0.5..1.0>] --out <dir>`、`apply <theme> [--scale <0.5..1.0>]`、`restore`、`status`。
  - 与 GUI 共享 `backup.json` / `config.json` / `Active/` 契约；支持 CI 校验全部 8 套皮肤导出，并让用户在切片 1 完成时率先在 Windows 10/11 命令行实机试用换上、缩放与还原。
- `windows/crates/paw-cursor-app`（Windows 托盘小应用 `PawCursor.exe`，`#![windows_subsystem = "windows"]`）：
  - **绘制与高 DPI**：系统自带 `gdiplus.dll` 抗锯齿绘制圆角卡片、缩略图、勾选角标与滑块，内嵌 `PerMonitorV2` 应用清单（manifest）；小视窗外框用每像素透明的 `WS_EX_LAYERED` + `UpdateLayeredWindow`（32 位预乘 alpha DIB），保留旧 24 逻辑 px 圆角半径与 DPI 缩放规则，去掉窗口区域使角外透明像素可点穿；位图内自绘柔和下偏阴影（不改变卡片贴托盘与 `rcWork` 钳位位置，阴影底图用浮点一次算好、仅在尺寸/DPI/边距/浅深色模式变化时重算），卡片/分层位图按尺寸缓存复用避免每帧重分配；重绘统一经 `PostMessageW` 自定义消息合并后直接 `UpdateLayeredWindow`，`WM_PAINT` 仅作兜底。
  - **Win32 托盘与窗口硬约束**：
    1. 托盘宿主用不可见顶层 `WS_POPUP | WS_EX_TOOLWINDOW`（禁止 `HWND_MESSAGE`，确保接收 `TaskbarCreated` 广播）；
    2. 单实例 Named Mutex（`Local\PawCursorSingleInstance`）+ 二次启动先调用 `AllowSetForegroundWindow(existing_pid)` 再发自定义消息唤起小视窗；
    3. 右键菜单前后严格配 `SetForegroundWindow` + `PostMessageW(WM_NULL)`；
    4. 失焦自动隐藏加 ~200 ms 防反跳时间窗；
    5. 弹窗定位用 `Shell_NotifyIconGetRect` + 目标屏 `MonitorFromPoint` / `GetDpiForMonitor` / `rcWork` 钳位；
    6. 禁止把 `std::fs::canonicalize()` 的 `\\?\` 路径写入注册表或 `ShellExecuteW`；`Run` 键统一双引号包裹 `"<exe_path>"`。
       注册表 `query_string` / `query_dword` 在键不存在时返回「无值」（`Ok(None)`）而不是错误；只有 `ERROR_FILE_NOT_FOUND` 静默忽略，其他错误照旧记日志并返回错误。
    7. 开机自启时 Explorer 可能未就绪导致 `NIM_ADD` 失败：每 2 秒重试、最多 30 次（约 60 秒），同时仍监听 `TaskbarCreated` 补加；成功后才弹首次通知。读取开机自启状态时 `Run` 键/值不存在视为未开启、不记 error 日志，真正写入失败仍记 error。
  - **后台串行换肤与并发防护**：
    - 每次换肤输出到无碰撞目录 `%LOCALAPPDATA%\PawCursor\Active\gen-<unix_ms>-<pid>-<seq>\`。
    - 所有注册表写与光标刷新（`SystemParametersInfoW(SPI_SETCURSORS, 0, NULL, 0)` 即 `fWinIni=0`，成功后再用 `SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, …, SMTO_ABORTIFHUNG)` 尽力广播，广播失败不算换肤失败；2026-12 在 GitHub Actions Windows Server 2022/2025 云端实测 `SPIF_UPDATEINIFILE` 对 `SPI_SETCURSORS` 会返回 FALSE 且 `GetLastError` 为 0，`fWinIni=0` 返回 TRUE 且光标确实生效，注册表已由程序写好；`SPI_SETCURSORS` 失败才走 `SetSystemCursor` 后备，刷新真失败时回滚注册表与 backup，保证界面状态和实际光标一致）在单一后台串行执行器按递增 `op_gen` 取消号执行；写注册表前复核 `op_gen` 未过期；还原、退出（关闭保留）及系统注销（`WM_ENDSESSION`）递增 `op_gen` 并等待在途事务结束后再执行还原。
    - 旧 `gen-*` 目录清理严格 best-effort（忽略句柄占用报错，下次启动/换肤/还原时顺带清扫）。
- `.github/workflows/windows-build.yml`（CI 自动构建、单测与出包）：
  - 在 `windows-latest` 上执行：`cargo test --workspace` → 依赖红线检查（`cargo tree` 禁止 `image` / 高层 `windows` / WebView2 / 重型 HTTP crate）→ `cargo build --release` → `paw-cursor-cli` 校验 `art/placeholder` 并校验导出全部 8 套皮肤（`0.5` / `0.75` / `1.0`）→ 打包 `PawCursor-windows-x64.zip` 并断言 **≤ 3 MB** → 上传 Artifact 供真机下载。
- `.github/workflows/windows-smoke.yml`（云端换肤冒烟，脚本在 `.github/scripts/windows-smoke/`）：
  - push 到 `smoke/**` 或手动触发，在 `windows-2022` / `windows-2025` 矩阵上依次执行：换上橘猫爪 → 校验 17 槽位与光标指纹变化 → 启动 `PawCursor.exe` 8 秒确认存活 → 还原系统鼠标 → 生成并上传报告。

### 切片拆分

1. **切片 1（核心引擎 + CLI + CI 流水线）**：交付 `paw-cursor-core`、`paw-cursor-cli` 与 `.github/workflows/windows-build.yml`。做完后 CI 产出 `paw-cursor-cli.exe`，用户在 Windows 10/11 命令行实机验证 8 套猫爪、0.5×～1.0× 缩放、150%/200% DPI 下 `wait.ani` 动画、重启保持与精准还原。
2. **切片 2（托盘小视窗应用 + 绿色单文件打包）**：交付 `paw-cursor-app`（`PawCursor.exe` 托盘小视窗、4 列猫爪卡片、滑块防抖、开机启动、退出保留双模式、自定义皮肤目录）与 CI 自动产出 `PawCursor-windows-x64.zip`（≤ 3 MB），交付用户在 Windows 10/11 真机完整试用验收。

## 3. 特殊情况与已定取舍

- **技术栈**：Rust 原生 Win32，单 `.exe` 绿色版 + zip ≤ 3 MB（设计师 12-15 已定）。
- **鼠标大小调节**：应用内 `0.5×～1.0×` 滑块，透明画布 `(0, 0)` 缩放 + 32-bit BGRA DIB 编码，和 Mac 体验 1:1 对齐且顺带支持自定义 `paw.json + PNG` 目录（设计师 12-15 已定）。
- **多尺寸 `wait.ani` 降级兜底**：切片 1 真机验收显式在 150%/200% DPI 核查 3 档（`32/48/64`）`wait.ani`；若实测某机型多尺寸 `.ani` 异常，保留按当前系统光标尺寸生成单尺寸 `.ani` 的降级切换点。
- **已有用户自定义指针主题的还原**：忠实保存并按原值类型写回 `Scheme Source`、`(Default)` 与 17 槽位，不粗暴清空。
- **Windows SmartScreen**：首版不做代码签名，首次下载运行可能需点「仍要运行」，在 `windows/README.md` 注明。

## 4. 做到什么算合格

- **自动化验证（本地 `cargo check` / `cargo test` + GitHub Actions `windows-latest`）**：
  - `cargo test --workspace` 全量通过；单测不修改运行机器真实注册表或真实开机启动项。
  - `paw-cursor-cli.exe validate` 与 `export` 对全部 8 套内置皮肤与 `art/placeholder` 通过，并在 Windows 侧验证 `LoadImageW` 加载有效。
  - `PawCursor.exe` 发布构建成功，`PawCursor-windows-x64.zip` 体积 **≤ 3 MB**。
- **Windows 10/11 真机验收（用户试用）**：
  - 切片 1：命令行换上橘猫爪及其他皮肤、测 0.5×/0.75×/1.0×、在 150%/200% DPI 核查 `wait.ani` 与热点对齐、测重启保持与精确还原。
  - 切片 2：双击 `PawCursor.exe` 无 UAC 无黑框出现托盘图标；点击弹出 4 列 8 套猫爪小视窗清晰适配高 DPI；拖动滑块流畅不卡顿无糊边；「还原系统鼠标」「开机自动启动」「退出时保留猫爪」（含退出 0 MB 后台重启仍有效）与「自定义目录」放入皮肤热重载全部通过。
  - 真机复验（YOU-188/186）：分层窗口圆角抗锯齿与自绘柔和阴影（浅/深色、100%/150%/200% DPI）、角外透明像素点穿、卡片贴托盘与 `rcWork` 钳位；彩色橘猫爪/灰色还原态托盘图标；设置页「‹ 返回」与「退出应用」新位置；首次启动托盘系统通知只弹一次；开机自启托盘重试；日志无 Run 键缺失误报。

## 5. 这次不做什么

- 不做 MSI / NSIS 安装程序、不申请 Windows 代码签名证书、不上 Microsoft Store。
- 不做 Windows ARM64 原生交叉构建（先打 `x86_64-pc-windows-msvc`）。
- 不改 `art/`、`mac/`、`tools/` 现有实现。
- 不做与友宠的跨应用联动。

## 6. 允许改动的文件或目录

- 允许新增/改动：`windows/`、`.github/workflows/windows-build.yml`、`docs/plans/windows-v1.md`、`docs/decisions/0002-windows-rust-native.md`、`AGENTS.md`。
- 禁止改动：`art/`、`mac/`、`tools/`、`docs/plans/v1.md`、`docs/decisions/0001-private-cursor-api.md`。
