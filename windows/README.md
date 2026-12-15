# PawCursor for Windows（切片 1：核心引擎 + CLI）

Windows 10/11 x64 的 Rust 原生实现。本切片交付跨平台核心库 `paw-cursor-core` 与命令行工具 `paw-cursor-cli`；托盘小视窗应用在切片 2 交付。技术决定见 [决定 0002](../docs/decisions/0002-windows-rust-native.md)，完整方案见 [Windows 版方案](../docs/plans/windows-v1.md)。

## 目录

| 路径 | 内容 |
|---|---|
| `crates/paw-cursor-core` | 纯 Rust 核心库：编译期嵌入 8 套内置猫爪（仅 12 个 Windows 状态）、自定义 `paw.json + PNG` 皮肤目录、`0.5×～1.0×` 缩放与透明画布渲染、32-bit BGRA DIB `.cur`/`.ani` 编码与结构自检、17 槽位映射、注册表抽象与防污染备份/还原、偏好与共享状态机 |
| `crates/paw-cursor-cli` | `paw-cursor-cli` 命令行工具 |
| `../.github/workflows/windows-build.yml` | `windows-latest` CI：单测、Release 构建、全部皮肤校验与导出、上传 `paw-cursor-cli.exe` Artifact |

## 命令行用法

Windows 下的数据目录为 `%LOCALAPPDATA%\PawCursor\`：

- `backup.json`：首次换肤时对原注册表 `Scheme Source`、`(Default)` 与 17 槽位的完整快照（活跃会话期间不覆写原快照字段）；
- `config.json`：`selected_theme_id`、`cursor_scale`（默认 `1.0`）、`keep_cursor_on_quit`（默认 `true`）；
- `Active\gen-<unix_ms>-<pid>-<seq>\`：本次生成的 12 个 `.cur`/`.ani` 文件；
- `Themes\<dir>\`：自定义猫爪目录（`paw.json + PNG`，最低要求 `paw.json` 有效且包含 `arrow` 与可用 PNG，其余 11 种缺失时回退 `arrow`）。

```powershell
# 列出 8 套内置猫爪及 %LOCALAPPDATA%\PawCursor\Themes 下的自定义猫爪
paw-cursor-cli.exe list

# 校验任意皮肤目录（art/orange、art/placeholder 或自定义目录）
paw-cursor-cli.exe validate art\orange
paw-cursor-cli.exe validate art\placeholder

# 导出 12 个 .cur/.ani（11 个 .cur + wait.ani，自动 verify_cur/verify_ani 自检）
paw-cursor-cli.exe export orange --scale 0.75 --out out-orange
paw-cursor-cli.exe export art\placeholder --scale 0.5 --out out-placeholder

# 换上猫爪（Windows 10/11 真机；写 HKCU\Control Panel\Cursors 并 SPI_SETCURSORS 立即生效）
paw-cursor-cli.exe apply orange --scale 0.75
paw-cursor-cli.exe apply black --scale 1.0

# 查看当前活跃猫爪、倍率、备份状态与生成目录
paw-cursor-cli.exe status

# 按 backup.json 精准还原系统光标（原值类型、未展开原字符串、原键名大小写）
paw-cursor-cli.exe restore
```

`--scale` 只接受 `0.5 … 1.0` 内的有限数字；非数字、`NaN`/`inf` 或越界值会报错并以非零码退出，不会静默钳位。`apply` / `restore` 在非 Windows 平台返回明确提示且不修改任何系统状态。实机换肤后请务必 `restore`；`backup.json` 里的原快照可跨多次 `apply` 保留。

> Windows SmartScreen：首版不做代码签名，首次下载运行 `paw-cursor-cli.exe` 时可能提示「Windows 已保护你的电脑」，点「更多信息 → 仍要运行」即可。程序免管理员权限，无 UAC 弹窗。

## 本地验证与 CI

在仓库根目录运行（macOS / Linux 也可跑跨平台核心单测；本机 Rust 位于 `~/.cargo/bin`）：

```bash
export PATH="$HOME/.cargo/bin:$PATH"
export CARGO_TARGET_DIR="$PWD/.run/windows-core-cli/target"

# 核心库全量单测（8 套嵌入资源、自定义目录、缩放、CUR/ANI、备份还原 Mock、配置与状态机）
cargo test --manifest-path windows/Cargo.toml -p paw-cursor-core

# 全 workspace 单测（含 CLI 参数解析、非法 --scale、8 套皮肤 export 校验）
cargo test --manifest-path windows/Cargo.toml --workspace

# Windows 目标静态检查（验证全部 Win32 代码与 windows-sys features）
cargo check --manifest-path windows/Cargo.toml --workspace --target x86_64-pc-windows-msvc

# CLI 冒烟
cargo run --manifest-path windows/Cargo.toml -p paw-cursor-cli -- validate art/orange
cargo run --manifest-path windows/Cargo.toml -p paw-cursor-cli -- validate art/placeholder
cargo run --manifest-path windows/Cargo.toml -p paw-cursor-cli -- export orange --scale 0.75 --out .run/windows-core-cli/out-orange
```

GitHub Actions 流水线 `.github/workflows/windows-build.yml` 在 `push` 到 `wip/**`/`dev`/`main`、`pull_request` 与 `workflow_dispatch` 时触发，`windows-latest` 上依次执行：

1. `cargo test --manifest-path windows/Cargo.toml --workspace`（包含不修改注册表的 `LoadImageW + GetIconInfo` Win32 加载测试）；
2. `cargo build --manifest-path windows/Cargo.toml --release -p paw-cursor-cli`；
3. `paw-cursor-cli.exe validate art/placeholder`、校验并导出全部 8 套内置猫爪（`0.5` / `0.75` / `1.0` 三档）；
4. 上传 `paw-cursor-cli.exe` Artifact（`paw-cursor-cli-windows-x64`）供设计师真机下载试用。

测试只使用内存 `MockRegistry` / 临时目录，不读写真实 Windows 注册表、不开机启动项；Windows 加载测试只调用 `LoadImageW`/`GetIconInfo`。

## Windows 10/11 切片 1 真机验收清单

从 CI Artifact 下载 `paw-cursor-cli.exe`，在 Windows 10/11 x64 上以普通用户（非管理员）运行：

- [ ] `paw-cursor-cli.exe list` 按推荐顺序列出 8 套内置猫爪（`orange`、`black`、`calico`、`tuxedo`、`blue-white`、`white`、`silver-tabby`、`siamese`）；`%LOCALAPPDATA%\PawCursor\Themes\` 放入自定义 `paw.json + PNG` 目录后能列出，损坏目录被跳过并提示。
- [ ] `validate art\orange` 与 `validate art\placeholder` 成功（若本地无 `art/`，用 `export orange` 等内置 ID 验证；占位皮肤可 `export art\placeholder`）。
- [ ] `apply orange --scale 1.0` 后鼠标立即变为橘猫爪，`arrow`/`help`/`IBeam`/`Hand`/`No`/`SizeNS`/`SizeWE`/`SizeNWSE`/`SizeNESW`/`SizeAll` 等系统光标全部生效，热点位置符合预期；`status` 显示活跃猫爪、倍率、备份状态与生成目录。
- [ ] 依次 `apply` 其余 7 套内置猫爪，全部即时换上无残留；再次 `apply` 不同倍率时 `backup.json` 原快照字段未被覆写。
- [ ] `apply orange --scale 0.5`、`--scale 0.75`、`--scale 1.0` 三档大小变化明显且边缘清晰、无黑边；热点仍然对准。
- [ ] 在 150% 与 200% 显示缩放（高 DPI）下观察 `wait`/`AppStarting` 动画：24 帧流畅循环、大小正确、无模糊拉伸；`arrow` 等静态光标清晰。若某机型多尺寸 `.ani` 显示异常，记录机型/DPI 以便切片 2 启用单尺寸 `.ani` 降级兜底（核心已支持 `ani_sizes`）。
- [ ] `apply orange --scale 0.75` 后重启电脑（不退出会话）鼠标仍保持橘猫爪 75%（依赖 HKCU 持久化与 `Active\gen-*` 文件保留）。
- [ ] `restore` 后系统光标恢复为换肤前的主题/方案（包括原本自定义的指针方案、`REG_EXPAND_SZ` 原始未展开路径与原键名大小写），`status` 显示无活跃会话，`Active\gen-*` 被清理。
- [ ] 若中途曾 `apply` 多次，`restore` 仍还原到第一次 `apply` 之前的原始状态。
- [ ] 自定义猫爪：在 `%LOCALAPPDATA%\PawCursor\Themes\<name>\` 放入仅含 `arrow` 的 `paw.json + PNG`，`apply <name>` 后其余光标自动回退到 `arrow`；损坏 `paw.json` / 缺 `arrow` / 损坏 PNG 时命令报错且不破坏当前光标。
- [ ] 非 Windows 平台上 `apply`/`restore` 返回明确提示并非零退出；本项目仓库内 `cargo test --workspace` 全绿。
