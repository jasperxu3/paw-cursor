#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$ROOT"

CONFIG="${CONFIG:-release}"
SCRATCH="${SCRATCH:-$ROOT/.run/mac-app/build}"
DIST="$ROOT/build"
APP="$DIST/PawCursor.app"
ZIP="$DIST/PawCursor-mac.zip"
THEMES_DIR="$APP/Contents/Resources/Themes"
RECOMMENDED_THEMES=(orange black calico tuxedo blue-white white silver-tabby siamese)

export CLANG_MODULE_CACHE_PATH="${CLANG_MODULE_CACHE_PATH:-$ROOT/.run/mac-app/module-cache}"
mkdir -p "$CLANG_MODULE_CACHE_PATH"

swift build --disable-sandbox --package-path mac --scratch-path "$SCRATCH" -c "$CONFIG" --product paw-cursor-app
swift build --disable-sandbox --package-path mac --scratch-path "$SCRATCH" -c "$CONFIG" --product paw-cursor
swift build --disable-sandbox --package-path mac --scratch-path "$SCRATCH" -c "$CONFIG" --product paw-cursor-icon

BIN="$SCRATCH/$CONFIG/paw-cursor-app"
if [ ! -x "$BIN" ]; then
    echo "找不到构建产物：$BIN" >&2
    exit 1
fi
ICON_GEN="$SCRATCH/$CONFIG/paw-cursor-icon"
if [ ! -x "$ICON_GEN" ]; then
    echo "找不到图标生成器：$ICON_GEN" >&2
    exit 1
fi

rm -rf "$APP" "$ZIP"
mkdir -p "$APP/Contents/MacOS" "$THEMES_DIR"
cp "$BIN" "$APP/Contents/MacOS/paw-cursor-app"

ICON_TMP="$(mktemp -d "${TMPDIR:-/tmp}/PawCursorIcon.XXXXXX")"
trap 'rm -rf "$ICON_TMP"' EXIT
ICONSET_DIR="$ICON_TMP/AppIcon.iconset"
"$ICON_GEN" "$ICONSET_DIR"
iconutil -c icns "$ICONSET_DIR" -o "$APP/Contents/Resources/AppIcon.icns"

THEME_COUNT=0
for THEME in "${RECOMMENDED_THEMES[@]}"; do
    THEME_SOURCE="$ROOT/art/$THEME"
    if [ ! -f "$THEME_SOURCE/paw.json" ]; then
        continue
    fi
    THEME_DEST="$THEMES_DIR/$THEME.cape"
    mkdir -p "$THEME_DEST"
    # Every skin now has its own 24-frame single-cat wait loop, so each .cape
    # carries all of its non-SVG files (paw.json + PNGs) directly.
    find "$THEME_SOURCE" -maxdepth 1 -type f ! -name '*.svg' -exec cp {} "$THEME_DEST/" \;
    THEME_COUNT=$((THEME_COUNT + 1))
done
if [ "$THEME_COUNT" -eq 0 ]; then
    echo "没有可打入的内置猫爪主题（art/<花色>/paw.json）" >&2
    exit 1
fi

cat > "$APP/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key>
    <string>zh_CN</string>
    <key>CFBundleDisplayName</key>
    <string>Paw Cursor</string>
    <key>CFBundleExecutable</key>
    <string>paw-cursor-app</string>
    <key>CFBundleIconFile</key>
    <string>AppIcon</string>
    <key>CFBundleIdentifier</key>
    <string>org.pawcursor.app</string>
    <key>CFBundleInfoDictionaryVersion</key>
    <string>6.0</string>
    <key>CFBundleName</key>
    <string>PawCursor</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>1.4.0</string>
    <key>CFBundleVersion</key>
    <string>1</string>
    <key>LSMinimumSystemVersion</key>
    <string>14.0</string>
    <key>LSUIElement</key>
    <true/>
    <key>NSHighResolutionCapable</key>
    <true/>
</dict>
</plist>
PLIST
printf 'APPL????' > "$APP/Contents/PkgInfo"

codesign --force --sign - "$APP" >/dev/null
codesign --verify --deep --strict "$APP"
ditto -c -k --keepParent "$APP" "$ZIP"

SIZE="$(stat -f%z "$ZIP")"
LIMIT=$((16 * 1024 * 1024))
if [ "$SIZE" -gt "$LIMIT" ]; then
    echo "压缩包超过 16 MB：$SIZE 字节" >&2
    exit 1
fi

MB_WHOLE=$((SIZE / 1048576))
MB_FRAC=$(((SIZE % 1048576) * 100 / 1048576))
printf '应用：%s\n内置主题：%d 套\n压缩包：%s（%d.%02d MB）\n' "$APP" "$THEME_COUNT" "$ZIP" "$MB_WHOLE" "$MB_FRAC"
