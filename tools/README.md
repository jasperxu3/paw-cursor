# 出图脚本：一套猫爪 → Mac `.cape` + Windows `.cur`/`.ani`

输入是 `docs/plans/v1.md` 第 2 节规定的 `art/<猫爪名>/` 文件夹；换一套猫爪只换命令里的文件夹，命令不变。

## 安装与运行

在仓库根目录运行。依赖装在 `tools/.venv`，不装系统 Python：

```sh
python3 -m venv tools/.venv
tools/.venv/bin/python -m pip install -r tools/requirements.txt
tools/.venv/bin/python tools/build_assets.py art/orange --out build
tools/.venv/bin/python tools/build_assets.py --verify build/orange
tools/.venv/bin/python -m unittest discover -s tools/tests -v
```

默认输出根目录是 `build/`，最终结果在 `build/<输入文件夹名>/`（不进 git）。

## 禁用光标的灰色猫爪

规则：**禁用光标的猫爪为灰色、禁止标记保持红色**。猫爪部分按 Rec.709 亮度
（`Y = 0.2126R + 0.7152G + 0.0722B`）置灰，右下角红色禁止标记（红色、位置、描边）
保持不变。

```sh
tools/.venv/bin/python tools/grey_not_allowed.py
tools/.venv/bin/python tools/grey_not_allowed.py art/orange art/black
```

不带参数时批量处理 8 套内置皮肤 `art/<皮肤>/not-allowed.svg` 与
`not-allowed@{1,2,5,10}x.png`；脚本可重复运行（幂等）。SVG 只改猫爪部分，PNG
只保留禁止标记主标记「填充 ∪ 主描边」里的原像素（圆环
`3.95 - w_main/2 ≤ r ≤ 6.3 + w_main/2`、斜杠 `r ≤ 3.95 + w_main/2` 且
`|y'| ≤ 1.05 + w_main/2`，其中 `w_main` 从该套皮肤 SVG 的主标记路径解析，不加
额外余量）。保留区以外的所有像素，包括隔离描边、两个半圆镂空和边缘抗锯齿像素，
都和其他猫爪像素一样按亮度转灰，alpha 不变。SVG 里主标记路径
（`fill="#DE3E37"`）逐字不变，其余 `fill="none"` 隔离描边的 stroke 颜色也按同一
亮度公式转灰。不要手工重画这些图。

## 生成内容

`build/<猫爪名>/` 下：

- `<显示名>.cape/`：文件夹，内含 `paw.json` 和所有状态、所有分辨率的 PNG。Mac 打样工具
  `paw-cursor validate/apply/...` 现在读的是这种文件夹，所以可以直接读入校验或换上。
- `<显示名>.mousecape.cape`：同一套图的 Mousecape 通用 `.cape` 二进制 plist（决定 0001），
  包含 `Cursors`、各状态热点、帧数、帧时长和垂直帧条带 PNG，供 Mousecape 或后续 Mac 应用使用。
- `windows/`：每个状态一个 `.cur`（多帧状态为 `.ani`，含 32/64 px 与热点），
  加 `install.inf`（UTF-16LE）。Windows 角色对应关系：`arrow`→Arrow/Help/UpArrow/Pin/Person，
  `link`→Hand，`text`→IBeam/NWPen，`wait`→Wait/AppStarting，`crosshair`→crosshair，
  `grab-open`→Grab/SizeAll/Pan，`grab-closed`→Grabbing，`resize-*`→四个窗口缩放方向，
  `not-allowed`→No。主题含 `help` 状态时 Help 槽位使用 `help.cur`，缺失时回退
  `arrow.cur`；标准 17 个 Windows 槽位顺序不变。其余基础/补充状态也各自输出 `.cur` 文件。

输入支持 `docs/plans/v1.md` 第 2 节的全部 22 种状态（10 种补充状态可选）。
生成后脚本会自动校验：`.cape` 文件夹结构、Mousecape plist 字段与帧条带尺寸、CUR/ANI
文件头和帧数、每档热点、`install.inf` 引用，以及体积上限。

体积校验：Mac `.cape` 文件夹、Mousecape `.mousecape.cape` 文件和 Windows 文件夹单份各自不超过
10 MiB，同一套图三份输出合计不超过 20 MiB（实测 `orange` Mac `.cape` 约 1.49 MB、三份总和约
3.07 MB，各皮肤均大幅缩小）。单套皮肤 `paw.json` 的动画帧数上限 `MAX_FRAMES = 24`（与 macOS
一致），内置 8 套皮肤各有本猫 24 帧 `wait` 单猫踩印循环，每帧 52 ms，带 `@1x/@2x/@5x/@10x`
四档共 96 张 PNG，8 套互不相同；25 帧会被拒绝。Mousecape 帧条带 PNG 使用优化压缩。

Mac 端直接原生注册每套皮肤自己的 24 帧 `wait`（`@10x` 竖拼高 `320×24 = 7680 px`，低于
24576 px 上限），无后台分段轮换；`.mousecape.cape` 同样含完整 24 帧垂直条带。Windows 与 Mac 一致，嵌入每套皮肤自家的 `wait-01..24@2x.png`；`tools/build_assets.py`
按输入 `paw.json` 的帧数导出一套皮肤的 Windows `.ani`（内置皮肤目录为 24 帧）。

## Windows 文件来源

`.cur`/`.ani` 编码使用 [ful1e5/clickgen](https://github.com/ful1e5/clickgen)（MIT），
`install.inf` 的布局也按其 `packer/windows.py` 模板改写（MIT），已在 `build_assets.py` 注明；
未使用 Mousecape 或 capeify 的代码。Mousecape 光标数字 ID 对照参考了 Chromium
`webcursor_mac.mm` 的 CoreCursor 枚举（BSD 式许可）和系统的 `CGSCursorNameForSystemCursor`。
