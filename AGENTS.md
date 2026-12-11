# 猫爪鼠标 paw-cursor · 项目事实

把整台电脑的鼠标换成猫爪，可以选不同的猫爪。先做 Mac，再做 Windows。产品背景、阶段和任务在 Linear 项目「猫爪鼠标 paw-cursor｜Mac + Windows」（Yourpet 团队，P-YOU-19）；当前方案见 `docs/plans/v1.md`。

## 技术栈

- **Mac**：macOS 14+，Swift 6，SwiftPM（不用 Xcode 工程）。菜单栏小应用 + 命令行。替换系统鼠标走私有接口（[决定 0001](docs/decisions/0001-private-cursor-api.md)）。
- **出图**：Python 3 脚本，一套图同时出 Mac 的 `.cape` 和 Windows 的 `.cur`/`.ani`（Windows 文件可用 clickgen，MIT）。
- **Windows**：第三阶段再定。

## 目录

| 目录 | 内容 |
|---|---|
| `mac/` | Mac 应用和命令行（SwiftPM 包） |
| `tools/` | 出图脚本 |
| `art/<猫爪名>/` | 每套猫爪的定稿源图、热点表和导出结果 |
| `windows/` | Windows 版（第三阶段） |
| `docs/plans/`、`docs/decisions/` | 方案、已拍板的技术决定 |

还没建的目录，第一个用到它的任务再建。素材过程文件（生图候选、参考图）放 `~/Documents/paw-cursor-assets/`，不进仓库。

## 构建与验证

待补充：第一个代码任务建好 SwiftPM 包和出图脚本后，把快测、全量命令写在这里。SwiftPM 命令都加 `--disable-sandbox`。

**真实桌面**：替换系统鼠标会改变设计师正在用的整台电脑。执行方只在任务书允许时运行「换上」，运行后必须立刻「还原」；单元测试不能调用真的注册接口。

## 许可

- 可以借鉴：tonsky/macos-cursors-comic-book（MIT，`capeapply.m` 作者 kgoh）、ful1e5/clickgen（MIT）。借鉴代码时在源文件和 README 注明出处。
- 不能用代码：Mousecape 原版和 Mousecape-swiftUI（禁止商用或再分发）。
- 设计师给的猫爪参考图是图库素材，只看风格，不能描、不能进仓库。

## 分支

远程仓库：GitHub 私密仓库 `jasperxu3/paw-cursor`，默认分支 `main`，日常开发分支 `dev`。每个阶段一个工作区 `../paw-cursor-w-m<阶段号>`（分支 `wip/m<阶段号>`，由编排方从 `origin/dev` 建），同一阶段的任务按顺序在里面做、各改各的目录，阶段审查通过后由编排方提交并 PR 合进 `dev`；`main` 只在阶段完成时合入，每次要设计师同意。

## Linear 怎么记

和友宠项目同一套写法，见 Linear 项目概述末尾「任务怎么写」。

## 文档

| 文档 | 管什么 |
|---|---|
| `docs/plans/v1.md` | 第一版范围、阶段和取舍 |
| `docs/decisions/` | 已拍板的技术决定，一个决定一个文件 |

同一类规则只写在一份文档里，其他地方只放链接。改了代码导致文档过期，要同一次一起改。

## 踩过的坑

（暂无）
