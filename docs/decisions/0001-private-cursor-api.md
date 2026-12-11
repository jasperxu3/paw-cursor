# 0001 Mac 端用私有接口替换系统鼠标

日期：2026-12-11 · 状态：已定

## 背景

macOS 没有公开接口能替换整台电脑的鼠标；`NSCursor` 只管自己应用的窗口。

## 决定

- Mac 端通过 WindowServer 的私有接口（`CGSRegisterCursorWithImages` 一类）注册系统鼠标。思路参考 tonsky/macos-cursors-comic-book 的 `capeapply.m`（MIT，作者 kgoh），借鉴时在源文件和 README 注明出处。
- Mousecape 原版和 SwiftUI 版的代码不使用（许可禁止商用或再分发）。
- 一套猫爪用 Mousecape 通用的 `.cape` 格式保存，方便和现有工具互相打开。
- 注册只在本次登录有效，换显示器可能被系统冲掉：应用常驻后台，登录、显示器变化、唤醒后重新注册。

## 代价

- 上不了 Mac App Store，只能官网或 GitHub 下载。
- macOS 大版本更新后可能要跟着修（macOS 26/27 的箭头就多了几个名字要一起注册）。
