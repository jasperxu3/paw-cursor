# Paw Cursor for Windows

Windows 11 x64 的 Rust 原生 Win32 实现，绿色免安装，单文件 `PawCursor.exe`。

## 从源码构建

在仓库根目录运行（Windows 上构建；macOS / Linux 可跑跨平台单测和 Windows 目标静态检查）：

```sh
cargo test --manifest-path windows/Cargo.toml --workspace
cargo check --manifest-path windows/Cargo.toml --workspace --all-targets --target x86_64-pc-windows-msvc
cargo build --manifest-path windows/Cargo.toml --release -p paw-cursor-cli -p paw-cursor-app
```

产物在 `windows/target/release/`：`PawCursor.exe`（托盘应用）和 `paw-cursor-cli.exe`（命令行）。

## 命令行

```powershell
paw-cursor-cli.exe list [--themes-dir <目录>]
paw-cursor-cli.exe validate art\orange
paw-cursor-cli.exe export orange --scale 0.75 --out out-orange
paw-cursor-cli.exe apply orange --scale 0.75
paw-cursor-cli.exe status
paw-cursor-cli.exe restore
```

`--scale` 只接受 `0.5～1.0` 内的有限数字，不传默认 `1.0`。`apply` 和 `restore` 只在 Windows 上修改系统状态，其他平台会提示并退出；实机换上后请立刻 `restore`。

## 数据与设置

- `%LOCALAPPDATA%\PawCursor\`：数据目录，包含 `backup.json`（原光标快照）、`config.json`（偏好）、`Active\`（本次生成的 `.cur`/`.ani`）。
- `%LOCALAPPDATA%\PawCursor\logs\paw-cursor.log`：`apply` / `restore` 起止与失败日志，追加写入并轮转。
- `%LOCALAPPDATA%\PawCursor\Themes\<名称>\`：自定义猫爪目录（`paw.json` + PNG），每次展开小视窗重新扫描。
- 开机自启写入当前用户注册表 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` 的 `PawCursor` 值（路径带双引号）；关闭开关会删除该值。

## 原理与限制

- 免管理员权限：直接读写当前用户注册表 `HKCU\Control Panel\Cursors`，并调用 `SystemParametersInfoW(SPI_SETCURSORS, 0, NULL, 0)` 刷新；只有刷新失败时才走逐槽位 `SetSystemCursor` 后备。
- 当前版本未签名：首次运行出现 SmartScreen 提示时，点「更多信息 → 仍要运行」；Windows 11 若开启「智能应用控制」，未签名程序会被直接阻止，需要先在 Windows 安全中心关闭。
- 还原走 `SetSystemCursor` 后备时，文字（IBeam）和十字光标没有默认文件可加载会被跳过，需要重新登录或系统刷新后才恢复。

## CI

`.github/workflows/windows-build.yml`：在 `windows-latest` 上跑单测、依赖红线检查、Release 构建、校验并导出 8 套内置猫爪，打包 `PawCursor-windows-x64.zip`（含 `PawCursor.exe` 与 `README.txt`）并上传 Artifact。
`.github/workflows/windows-smoke.yml`：push 到 `smoke/**` 或手动触发，在 `windows-2022` / `windows-2025` 上换上橘猫爪、检查 17 槽位与光标指纹变化、启动 `PawCursor.exe` 8 秒确认存活、还原并上传报告。
