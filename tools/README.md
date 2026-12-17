# 出图脚本：一套猫爪 → Mac `.cape` + Windows `.cur`/`.ani`

输入是 `art/<猫爪名>/` 文件夹（格式见下一节「猫爪文件格式」），换一套猫爪只换命令里的文件夹。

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

## 猫爪文件格式

每套猫爪一个文件夹 `art/<猫爪名>/`。

- `paw.json`：顶层字段 `name`（显示名，如「橘猫爪」）和 `cursors`。`cursors` 下每种状态一个对象，字段为 `hotSpot`（`x`、`y`）、`frameCount` 和 `frameDuration`（每帧时长，单位秒；单帧填 0，动画填大于 0 的数，例如 `0.052`）。
- 点击位置 `hotSpot` 按 32×32 pt 的格子、左上角为原点，取值 0～31。
- 静态状态：矢量源 `<状态>.svg`（按需保留，构建只读取 `paw.json` 和 PNG），透明 PNG `<状态>@1x.png`、`@2x`、`@5x`、`@10x`，分别对应 32、64、160、320 px。
- 动画状态：每帧一张透明 PNG，从 `-01` 开始连续编号，例如 `<状态>-01@2x.png`、`<状态>-02@2x.png`；帧数由 `paw.json` 的 `frameCount` 决定。同一状态在提供的每个分辨率下都要有完整连续帧。
- Mac 单条动画光标最多 24 帧（`frameCount` 上限 24，25 帧会被拒绝）；每个状态至少要有一个受支持分辨率的 PNG。
- 状态名（基础 12 种）：`arrow` 默认、`link` 指链接、`text` 文字输入、`wait` 等待、`grab-open` 张手、`grab-closed` 握拳、`resize-ew` 左右、`resize-ns` 上下、`resize-nwse` 和 `resize-nesw` 两条斜向、`not-allowed` 不能点、`crosshair` 十字准星。
- 补充状态名（可选，10 种）：`copy` 复制、`make-alias` 建替身、`context-menu` 右键菜单、`help` 帮助、`zoom-in` 放大、`zoom-out` 缩小、`text-vertical` 竖排文字、`screenshot-selection` 截屏选区、`screenshot-window` 截屏窗口、`poof` 拖出消失。Mac 缺失时按语义回退到对应基础状态；Windows 缺失时回退到 `arrow`。

内置猫爪各有本猫的 24 帧 `wait` 单猫踩印循环，每帧 52 ms，带 `@1x/@2x/@5x/@10x` 四档；Windows 使用 64×64 的 `@2x` 帧，ANI 帧时长约为 50 ms。Mac 主题至少需要包含 `arrow` 和 `link`；Windows 主题至少需要包含 `arrow` 和可用的 `arrow` PNG。

## 生成内容

`build/<猫爪名>/` 下：

- `<显示名>.cape/`：文件夹，内含 `paw.json` 和所有状态、所有分辨率的 PNG，Mac 的 `paw-cursor validate/apply` 可直接读取。
- `<显示名>.mousecape.cape`：Mousecape 通用 `.cape` 二进制 plist，包含 `Cursors`、各状态热点、帧数、帧时长和垂直帧条带 PNG。
- `windows/`：每个状态一个 `.cur`（多帧状态为 `.ani`，含 32/64 px 与热点），加 `install.inf`（UTF-16LE）。Windows 角色对应：`arrow`→Arrow/Help/UpArrow/Pin/Person，`link`→Hand，`text`→IBeam/NWPen，`wait`→Wait/AppStarting，`crosshair`→crosshair，`grab-open`→Grab/SizeAll/Pan，`grab-closed`→Grabbing，`resize-*`→四个窗口缩放方向，`not-allowed`→No；主题含 `help` 时 Help 槽位使用 `help.cur`，缺失时回退 `arrow.cur`。

生成后脚本会自动校验：`.cape` 文件夹结构、Mousecape plist 字段与帧条带尺寸、CUR/ANI 文件头和帧数、每档热点、`install.inf` 引用，以及输出体积上限。

## 禁用光标的灰色猫爪

规则：**禁用光标的猫爪为灰色、禁止标记保持红色**。猫爪部分按 Rec.709 亮度置灰，右下角红色禁止标记保持不变；不要手工重画这些图。

```sh
tools/.venv/bin/python tools/grey_not_allowed.py
tools/.venv/bin/python tools/grey_not_allowed.py art/orange art/black
```

不带参数时批量处理 8 套内置皮肤；脚本可重复运行（幂等）。

## Windows 文件来源

`.cur`/`.ani` 编码使用 [ful1e5/clickgen](https://github.com/ful1e5/clickgen)（MIT），`install.inf` 的布局也按其 `packer/windows.py` 模板改写（MIT），已在 `build_assets.py` 注明；未使用 Mousecape 或 capeify 的代码。Mousecape 光标数字 ID 对照参考了 Chromium `webcursor_mac.mm` 的 CoreCursor 枚举（BSD 式许可）和系统的 `CGSCursorNameForSystemCursor`。
