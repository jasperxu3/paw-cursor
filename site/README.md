# Paw Cursor 官网落地页

单文件 `index.html`（内联 CSS/JS，无构建）。素材在 `assets/paws/<id>/`（从 `art/<id>/` 复制），字体在 `assets/fonts/`（自托管 woff2，不请求外链）。

## 本地预览
```bash
cd site && python3 -m http.server 8787   # 打开 http://localhost:8787/
```
参数：`?lang=zh|en`、`?static=1` 跳过开场动画（截图用）、`?paw=<id>` 指定猫爪、`?system=1` 以「已还原」状态打开。

## 下载与素材
- `index.html` 中的 `LINKS` 指向 GitHub Release 里的 `PawCursor-<版本>-mac.dmg` 和 `PawCursor-<版本>-windows-x64.exe`（dmg 由 Release 里的 Mac 应用制作，exe 取自 Windows ZIP）。发新版时先把这两个文件传到 Release，再更新这里和仓库首页的下载链接。
- Mac 与 Windows 桌面端的顶部下载按钮和主按钮按系统选择版本，手机、平板和无法识别的平台点击顶部下载时可选择版本。
- 热点写在 JS 的 `HOT_ALL`，来自各 `art/<id>/paw.json`；换图后需同步。

## 图标
`assets/app-icon.png` 取自 `build/PawCursor*.app/Contents/Resources/AppIcon.icns`（`sips -z 256 256` 转 PNG），导航 Logo 和 favicon 共用；`favicon.ico` 由它转出（`sips -z 64 64 -s format ico assets/app-icon.png --out favicon.ico`）。

## 字体
寒蝉圆黑体（中文）、Fredoka（英文标题）、Red Hat Text（英文正文和小视窗），均为 SIL OFL 1.1，许可原文在 `assets/fonts/*-OFL.txt`。
改了页面文案后重新截字：`.run/landing/.venv/bin/python site/scripts/subset_fonts.py`（依赖和源字体位置见脚本开头注释）。
