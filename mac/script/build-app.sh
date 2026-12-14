#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$ROOT"

CONFIG="${CONFIG:-release}"
SCRATCH="$ROOT/.run/mac-app/build"
DIST="$ROOT/build"
APP="$DIST/PawCursor.app"
ZIP="$DIST/PawCursor-mac.zip"
THEME_SOURCE="$ROOT/art/orange"
THEME_DEST="$APP/Contents/Resources/Themes/橘猫爪.cape"

export CLANG_MODULE_CACHE_PATH="${CLANG_MODULE_CACHE_PATH:-$ROOT/.run/mac-app/module-cache}"
mkdir -p "$CLANG_MODULE_CACHE_PATH"

if [ ! -f "$THEME_SOURCE/paw.json" ]; then
    echo "缺少内置猫爪主题：$THEME_SOURCE/paw.json" >&2
    exit 1
fi

swift build --disable-sandbox --package-path mac --scratch-path "$SCRATCH" -c "$CONFIG" --product paw-cursor-app
swift build --disable-sandbox --package-path mac --scratch-path "$SCRATCH" -c "$CONFIG" --product paw-cursor

BIN="$SCRATCH/$CONFIG/paw-cursor-app"
if [ ! -x "$BIN" ]; then
    echo "找不到构建产物：$BIN" >&2
    exit 1
fi

rm -rf "$APP" "$ZIP"
mkdir -p "$APP/Contents/MacOS" "$THEME_DEST"
cp "$BIN" "$APP/Contents/MacOS/paw-cursor-app"
cp "$THEME_SOURCE/paw.json" "$THEME_DEST/paw.json"
find "$THEME_SOURCE" -maxdepth 1 -type f -name '*.png' -exec cp {} "$THEME_DEST/" \;

cat > "$APP/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key>
    <string>zh_CN</string>
    <key>CFBundleDisplayName</key>
    <string>猫爪鼠标</string>
    <key>CFBundleExecutable</key>
    <string>paw-cursor-app</string>
    <key>CFBundleIdentifier</key>
    <string>org.pawcursor.app</string>
    <key>CFBundleInfoDictionaryVersion</key>
    <string>6.0</string>
    <key>CFBundleName</key>
    <string>PawCursor</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>1.0</string>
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
ditto -c -k --keepParent "$APP" "$ZIP"

SIZE="$(stat -f%z "$ZIP")"
LIMIT=$((3 * 1024 * 1024))
if [ "$SIZE" -gt "$LIMIT" ]; then
    echo "压缩包超过 3 MB：$SIZE 字节" >&2
    exit 1
fi

MB_WHOLE=$((SIZE / 1048576))
MB_FRAC=$(((SIZE % 1048576) * 100 / 1048576))
printf '应用：%s\n压缩包：%s（%d.%02d MB）\n' "$APP" "$ZIP" "$MB_WHOLE" "$MB_FRAC"
