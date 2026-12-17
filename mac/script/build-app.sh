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
ICON_DOC="$ICON_TMP/AppIcon.icon"
mkdir -p "$ICON_DOC/Assets"
"$ICON_GEN" "$ICONSET_DIR" "$ICON_DOC/Assets/paw.png"
iconutil -c icns "$ICONSET_DIR" -o "$APP/Contents/Resources/AppIcon.icns"

# macOS 26+: Icon Composer document (solid white fill + paw layer, no glass) compiled by actool
# into Assets.car so the system does not wrap the icon in its grey frame. Falls back to the icns.
HAS_ASSET_ICON=0
cat > "$ICON_DOC/icon.json" <<'ICONJSON'
{
  "fill" : {
    "solid" : "extended-srgb:1.00000,1.00000,1.00000,1.00000"
  },
  "groups" : [
    {
      "layers" : [
        {
          "glass" : false,
          "hidden" : false,
          "image-name" : "paw.png",
          "name" : "paw"
        }
      ],
      "shadow" : {
        "kind" : "none",
        "opacity" : 0
      },
      "translucency" : {
        "enabled" : false,
        "value" : 0
      }
    }
  ],
  "supported-platforms" : {
    "squares" : "shared"
  }
}
ICONJSON
if xcrun --find actool >/dev/null 2>&1; then
    ACTOOL_OUT="$ICON_TMP/actool"
    mkdir -p "$ACTOOL_OUT"
    if xcrun actool "$ICON_DOC" --compile "$ACTOOL_OUT" --output-format human-readable-text \
        --notices --warnings --errors --platform macosx --minimum-deployment-target 14.0 \
        --app-icon AppIcon --output-partial-info-plist "$ICON_TMP/actool-partial.plist" >"$ICON_TMP/actool.log" 2>&1 \
        && [ -f "$ACTOOL_OUT/Assets.car" ]; then
        cp "$ACTOOL_OUT/Assets.car" "$APP/Contents/Resources/Assets.car"
        HAS_ASSET_ICON=1
    else
        echo "警告：actool 编译 .icon 失败，只带 AppIcon.icns（macOS 26+ 会显示系统灰框）" >&2
        cat "$ICON_TMP/actool.log" >&2 || true
    fi
else
    echo "警告：找不到 actool，只带 AppIcon.icns（macOS 26+ 会显示系统灰框）" >&2
fi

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
if [ "$HAS_ASSET_ICON" -eq 1 ]; then
    /usr/libexec/PlistBuddy -c "Add :CFBundleIconName string AppIcon" "$APP/Contents/Info.plist"
fi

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
