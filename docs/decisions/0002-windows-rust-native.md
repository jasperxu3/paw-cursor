# 0002 Windows 端采用 Rust 原生 Win32 与 32-bit DIB 动态缩放编码

日期：2026-12-15 · 状态：已定

## 背景

Windows 版需要在免管理员提权（无 UAC 弹窗）、零外部运行库依赖、压缩包 ≤ 3 MB 的前提下，交付与 Mac 版体验对齐的 8 套猫爪托盘小视窗与 `0.5×～1.0×` 大小调节；且开发宿主机为 macOS，需要能够在本地快速完成核心单测与 Windows 目标的静态类型检查。

## 决定

- **技术栈**：采用 Rust 原生 Win32（Cargo workspace 放 `windows/`，仅依赖轻量 `png` 解码 + 按需 feature 的 `windows-sys` + 系统自带 `gdiplus.dll`，不引入 Electron / WebView2 / .NET 运行时）。
- **替换系统光标方式**：直接读写当前用户注册表 `HKCU\Control Panel\Cursors`（17 个标准槽位 + `Scheme Source` + `(Default)`），调用 `SystemParametersInfoW(SPI_SETCURSORS, 0, NULL, 0)`（`fWinIni=0`）免提权即时刷新，成功后尽力广播，失败才走 `SetSystemCursor` 后备；2026-12 在 GitHub Actions Windows Server 2022/2025 云端实测 `SPIF_UPDATEINIFILE` 对 `SPI_SETCURSORS` 会返回 FALSE 且 `GetLastError` 为 0，而 `fWinIni=0` 返回 TRUE 且光标确实生效，且注册表已由程序写好；不走需要 UAC 写 `HKLM` 的 `install.inf`。
- **缩放与编码格式**：
  - 静态 `.cur`（`32/48/64/96` px）与 24 帧（52 ms，ANI 量化为 3 jiffies ≈ 50 ms）`wait.ani`（`32/48/64` px）采用与 Windows 原生 `aero_*.cur`/`aero_busy.ani` 一致的 **32-bit 非预乘 BGRA DIB + 1-bpp bottom-up AND mask**（按 `alpha == 0` 置 `1`），避免 PNG-in-CUR 在 `.ani` 的兼容风险与重编码开销。
  - 所有状态统一在固定标准透明画布上按 `(0, 0)` 左上角锚点缩放绘制到 `W = round(Canvas * scale)` 并同步缩放热点，避免 Windows 自动把小尺寸光标拉回全屏大而变糊。
- **内置资源裁剪**：编译期从 `art/` 只嵌入 Windows 实际用到的 12 种状态（静态 11 种 `@5x` + 每套皮肤自己的 24 帧 64×64 `wait` `@2x`，8 套共 192 帧，合计约 0.99 MiB），保证最终绿色单文件 `PawCursor-windows-x64.zip ≤ 3 MB`。

## 代价

- 托盘小视窗 UI 采用 Win32 + GDI+ 手写自绘，UI 迭代速度慢于 WebView/SwiftUI，但换来零依赖、极小体积与稳定高 DPI 表现。
- 首版不做代码签名与 MSI 安装器，首次下载运行可能出现 Windows SmartScreen 提示。
