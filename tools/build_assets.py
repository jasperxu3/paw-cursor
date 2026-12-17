#!/usr/bin/env python3
"""Build Mac .cape and Windows .cur/.ani cursor assets from an art/<name>/ folder.

Input layout is documented in the 「猫爪文件格式」 section of tools/README.md:
  paw.json + <state>@1x.png/@2x/@5x/@10x (or <state>-01@... for animation).

The output directory (<out>/<input-folder-name>/) contains:
  <display name>.cape/            folder readable by the Mac prototype's
                                  CursorTheme(directory:) (validate/apply)
  <display name>.mousecape.cape   Mousecape-compatible plist (same data)
  windows/*.cur|*.ani + install.inf

Windows cursor encoding uses ful1e5/clickgen (MIT):
https://github.com/ful1e5/clickgen
The install.inf layout follows clickgen's packer/windows.py template (MIT).
Mousecape/capeify source code is not used.
"""

from __future__ import annotations

import argparse
import io
import json
import math
import plistlib
import re
import shutil
import struct
import sys
from dataclasses import dataclass, field
from pathlib import Path
from typing import Dict, List, Optional, Sequence, Tuple

from PIL import Image

# clickgen (MIT) provides the Windows CUR/ANI writers.
from clickgen.cursors import CursorFrame, CursorImage
from clickgen.writer.windows import to_win

SCALES = (1, 2, 5, 10)
POINT_SIZE = 32
MAX_FRAMES = 24
MAX_TOTAL_BYTES = 20 * 1024 * 1024  # 20 MiB
MAX_PLATFORM_BYTES = 10 * 1024 * 1024  # 10 MiB per platform output (Mac or Windows)
WINDOWS_SIZES = (32, 64)

CURSOR_STATES = (
    "arrow",
    "link",
    "text",
    "wait",
    "grab-open",
    "grab-closed",
    "resize-ew",
    "resize-ns",
    "resize-nwse",
    "resize-nesw",
    "not-allowed",
    "crosshair",
    "copy",
    "make-alias",
    "context-menu",
    "help",
    "zoom-in",
    "zoom-out",
    "text-vertical",
    "screenshot-selection",
    "screenshot-window",
    "poof",
)

# macOS cursor identifiers used in Mousecape's .cape format.
# Numeric IDs follow Chromium's CoreCursor enum reference
# (content/common/cursors/webcursor_mac.mm, BSD-style license) and the
# standard identifiers shown by CGSCursorNameForSystemCursor.
MAC_CAPE_IDS: Dict[str, Tuple[str, ...]] = {
    "arrow": (
        "com.apple.coregraphics.Arrow",
        "com.apple.cursor.0",
        "com.apple.cursor.6",
    ),
    "link": ("com.apple.cursor.13",),
    "text": ("com.apple.coregraphics.IBeam", "com.apple.cursor.1"),
    "wait": (
        "com.apple.cursor.4",
        "com.apple.coregraphics.Wait",
        "com.apple.cursor.14",
        "com.apple.cursor.15",
        "com.apple.cursor.16",
    ),
    "grab-open": (
        "com.apple.cursor.12",
        "com.apple.cursor.39",
        "com.apple.coregraphics.Move",
    ),
    "grab-closed": ("com.apple.cursor.11",),
    "resize-ew": (
        "com.apple.cursor.28",
        "com.apple.cursor.19",
        "com.apple.cursor.17",
        "com.apple.cursor.18",
        "com.apple.cursor.27",
        "com.apple.cursor.38",
    ),
    "resize-ns": (
        "com.apple.cursor.32",
        "com.apple.cursor.23",
        "com.apple.cursor.21",
        "com.apple.cursor.22",
        "com.apple.cursor.31",
        "com.apple.cursor.36",
    ),
    "resize-nwse": (
        "com.apple.cursor.34",
        "com.apple.cursor.33",
        "com.apple.cursor.35",
    ),
    "resize-nesw": (
        "com.apple.cursor.30",
        "com.apple.cursor.29",
        "com.apple.cursor.37",
    ),
    "not-allowed": ("com.apple.cursor.3",),
    "crosshair": ("com.apple.cursor.20", "com.apple.cursor.41"),
    "copy": ("com.apple.cursor.5", "com.apple.coregraphics.Copy"),
    "make-alias": ("com.apple.cursor.2", "com.apple.coregraphics.Alias"),
    "context-menu": (
        "com.apple.cursor.24",
        "com.apple.coregraphics.ArrowCtx",
    ),
    "help": ("com.apple.cursor.40",),
    "zoom-in": ("com.apple.cursor.42",),
    "zoom-out": ("com.apple.cursor.43",),
    "text-vertical": ("com.apple.cursor.26",),
    "screenshot-selection": ("com.apple.cursor.7", "com.apple.cursor.8"),
    "screenshot-window": ("com.apple.cursor.9", "com.apple.cursor.10"),
    "poof": ("com.apple.cursor.25",),
}

# Standard Windows cursor scheme slots and the way our states fill them.
WINDOWS_SCHEME_ROLES = (
    "Arrow",
    "Help",
    "AppStarting",
    "Wait",
    "crosshair",
    "IBeam",
    "NWPen",
    "No",
    "SizeNS",
    "SizeWE",
    "SizeNWSE",
    "SizeNESW",
    "SizeAll",
    "UpArrow",
    "Hand",
    "Pin",
    "Person",
)

WINDOWS_ROLE_STATE: Dict[str, str] = {
    "Arrow": "arrow",
    "Help": "help",
    "AppStarting": "wait",
    "Wait": "wait",
    "crosshair": "crosshair",
    "precisionhair": "crosshair",
    "IBeam": "text",
    "NWPen": "text",
    "No": "not-allowed",
    "SizeNS": "resize-ns",
    "SizeWE": "resize-ew",
    "SizeNWSE": "resize-nwse",
    "SizeNESW": "resize-nesw",
    "Grab": "grab-open",
    "SizeAll": "grab-open",
    "UpArrow": "arrow",
    "Hand": "link",
    "Pin": "arrow",
    "Person": "arrow",
    "Pan": "grab-open",
    "Grabbing": "grab-closed",
}


class AssetError(Exception):
    """Input or output failed validation."""


@dataclass
class CursorSpec:
    state: str
    hot_spot: Tuple[int, int]
    frame_count: int
    frame_duration: float
    # scale -> ordered frame PNG paths
    frames_by_scale: Dict[int, List[Path]] = field(default_factory=dict)


@dataclass
class Theme:
    directory: Path
    name: str
    cursors: List[CursorSpec]

    @property
    def safe_name(self) -> str:
        name = re.sub(r'[\\/:*?"<>|\x00-\x1f]', "_", self.name).strip(". ")
        return name or self.directory.name

    @property
    def identifier_slug(self) -> str:
        slug = re.sub(r"[^A-Za-z0-9_.-]+", "_", self.directory.name).strip("._-")
        return slug or "theme"


def _is_number(value: object) -> bool:
    return isinstance(value, (int, float)) and not isinstance(value, bool)


def load_theme(directory: Path) -> Theme:
    directory = directory.resolve()
    manifest_path = directory / "paw.json"
    try:
        manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    except FileNotFoundError:
        raise AssetError(f"缺少 {manifest_path}")
    except (OSError, ValueError) as error:
        raise AssetError(f"无法读取 paw.json：{error}")

    if not isinstance(manifest, dict):
        raise AssetError("paw.json 顶层必须是对象")
    name = manifest.get("name")
    if not isinstance(name, str) or not name.strip():
        raise AssetError("paw.json 的 name 不能为空")
    raw_cursors = manifest.get("cursors")
    if not isinstance(raw_cursors, dict) or not raw_cursors:
        raise AssetError("paw.json 的 cursors 至少要包含一种光标")

    files = sorted(p.name for p in directory.iterdir() if p.is_file())
    cursors: List[CursorSpec] = []
    for state in sorted(raw_cursors):
        if state not in CURSOR_STATES:
            raise AssetError(f"未知光标状态：{state}")
        settings = raw_cursors[state]
        if not isinstance(settings, dict):
            raise AssetError(f"{state} 的设置必须是对象")
        hot = settings.get("hotSpot")
        if not isinstance(hot, dict) or not _is_number(hot.get("x")) or not _is_number(hot.get("y")):
            raise AssetError(f"{state} 缺少有效的 hotSpot")
        hx, hy = int(hot["x"]), int(hot["y"])
        if not (0 <= hx < POINT_SIZE and 0 <= hy < POINT_SIZE):
            raise AssetError(f"{state} 的热点坐标必须在 0～31 之间")
        frame_count = settings.get("frameCount")
        duration = settings.get("frameDuration")
        if not isinstance(frame_count, int) or isinstance(frame_count, bool) or not (1 <= frame_count <= MAX_FRAMES):
            raise AssetError(f"{state} 的帧数必须在 1～{MAX_FRAMES} 之间")
        if not _is_number(duration) or not math.isfinite(float(duration)) or float(duration) < 0:
            raise AssetError(f"{state} 的帧时长必须以秒为单位")
        if frame_count > 1 and float(duration) <= 0:
            raise AssetError(f"{state} 的动画帧时长必须大于零")

        spec = CursorSpec(state, (hx, hy), frame_count, float(duration))
        for scale in SCALES:
            suffix = f"@{scale}x.png"
            still = f"{state}{suffix}"
            prefix = f"{state}-"
            numbered = []
            for file_name in files:
                if not (file_name.startswith(prefix) and file_name.endswith(suffix)):
                    continue
                index = file_name[len(prefix):-len(suffix)]
                if index.isdigit():
                    numbered.append(file_name)
            if frame_count == 1:
                if numbered:
                    raise AssetError(f"{state} 声明为单帧，请使用 {still}")
                if still not in files:
                    continue
                paths = [directory / still]
            else:
                if still in files:
                    raise AssetError(f"{state} 声明为动画，请使用编号 PNG")
                if not numbered:
                    continue
                expected = [f"{state}-{i:02d}{suffix}" for i in range(1, frame_count + 1)]
                missing = [f for f in expected if f not in numbered]
                extra = [f for f in sorted(numbered) if f not in expected]
                if missing:
                    raise AssetError(f"{state} 的帧数与 paw.json 不符，缺少 {missing[0]}")
                if extra:
                    raise AssetError(f"{state} 的帧数与 paw.json 不符，多出 {extra[0]}")
                paths = [directory / f for f in expected]
            pixels = POINT_SIZE * scale
            for path in paths:
                try:
                    with Image.open(path) as image:
                        image.verify()
                    with Image.open(path) as image:
                        if image.format != "PNG":
                            raise AssetError(f"{path.name} 不是 PNG")
                        if image.size != (pixels, pixels):
                            raise AssetError(f"{path.name} 必须是 {pixels}×{pixels} px")
                except AssetError:
                    raise
                except Exception as error:
                    raise AssetError(f"无法读取 {path.name}：{error}")
            spec.frames_by_scale[scale] = paths
        if not spec.frames_by_scale:
            example = f"{state}@1x.png" if frame_count == 1 else f"{state}-01@2x.png"
            raise AssetError(f"{state} 缺少 PNG，例如 {example}")
        cursors.append(spec)
    return Theme(directory, name.strip(), cursors)


def _strip_png(paths: Sequence[Path], pixels: int) -> bytes:
    """Stack animation frames top-to-bottom into one PNG sprite sheet."""
    frames = []
    for path in paths:
        with Image.open(path) as image:
            frames.append(image.convert("RGBA"))
    if not frames:
        raise AssetError("动画没有帧")
    if len(frames) == 1:
        return Path(paths[0]).read_bytes()
    sheet = Image.new("RGBA", (pixels, pixels * len(frames)), (0, 0, 0, 0))
    for index, frame in enumerate(frames):
        if frame.size != (pixels, pixels):
            raise AssetError(f"动画帧尺寸不是 {pixels}×{pixels}")
        sheet.paste(frame, (0, index * pixels))
    buffer = io.BytesIO()
    sheet.save(buffer, format="PNG", compress_level=9, optimize=True)
    return buffer.getvalue()


def build_mousecape_plist(theme: Theme, path: Path) -> None:
    cursor_dict: Dict[str, dict] = {}
    for spec in theme.cursors:
        representations = []
        for scale in SCALES:
            paths = spec.frames_by_scale.get(scale)
            if not paths:
                continue
            pixels = POINT_SIZE * scale
            if spec.frame_count == 1:
                data = paths[0].read_bytes()
            else:
                data = _strip_png(paths, pixels)
            representations.append(data)
        entry = {
            "FrameCount": spec.frame_count,
            "FrameDuration": float(spec.frame_duration),
            "HotSpotX": float(spec.hot_spot[0]),
            "HotSpotY": float(spec.hot_spot[1]),
            "PointsHigh": float(POINT_SIZE),
            "PointsWide": float(POINT_SIZE),
            "Representations": representations,
        }
        for identifier in MAC_CAPE_IDS[spec.state]:
            cursor_dict[identifier] = entry
    cape = {
        "Author": "paw-cursor",
        "CapeName": theme.name,
        "CapeVersion": 1.0,
        "Cloud": False,
        "Cursors": cursor_dict,
        "HiDPI": True,
        "Identifier": f"org.pawcursor.{theme.identifier_slug}",
        "MinimumVersion": 2.0,
        "Version": 2.0,
    }
    path.write_bytes(plistlib.dumps(cape, fmt=plistlib.FMT_BINARY, sort_keys=True))


def _load_frame_image(path: Path, size: int) -> Image.Image:
    with Image.open(path) as image:
        image = image.convert("RGBA")
    if image.size != (size, size):
        image = image.resize((size, size), Image.Resampling.LANCZOS)
    return image


def _windows_frames(spec: CursorSpec) -> List[CursorFrame]:
    frames: List[CursorFrame] = []
    jiffies = max(1, int(round(spec.frame_duration * 60))) if spec.frame_count > 1 else 0
    for frame_index in range(spec.frame_count):
        images: List[CursorImage] = []
        for size in WINDOWS_SIZES:
            scale = size // POINT_SIZE
            paths = spec.frames_by_scale.get(scale)
            if paths is None:
                # Fall back to the closest available scale and resample.
                available = sorted(spec.frames_by_scale)
                scale = min(available, key=lambda candidate: abs(candidate * POINT_SIZE - size))
                paths = spec.frames_by_scale[scale]
            source = paths[frame_index]
            image = _load_frame_image(source, size)
            hot_x = int(round(spec.hot_spot[0] * size / POINT_SIZE))
            hot_y = int(round(spec.hot_spot[1] * size / POINT_SIZE))
            hot_x = min(hot_x, size - 1)
            hot_y = min(hot_y, size - 1)
            images.append(CursorImage(image=image, hotspot=(hot_x, hot_y), nominal=size))
        # clickgen's ANI writer converts delay to jiffies with round(delay * 2).
        delay = (jiffies / 2.0) if spec.frame_count > 1 else 0
        frames.append(CursorFrame(images, delay=delay))
    return frames


def build_windows_files(theme: Theme, windows_dir: Path) -> None:
    windows_dir.mkdir(parents=True, exist_ok=True)
    for spec in theme.cursors:
        frames = _windows_frames(spec)
        extension, blob = to_win(frames)
        (windows_dir / f"{spec.state}{extension}").write_bytes(blob)
    build_install_inf(theme, windows_dir / "install.inf")


def _inf_quote(text: str) -> str:
    return text.replace('"', "'")


def build_install_inf(theme: Theme, path: Path) -> None:
    states = [spec.state for spec in theme.cursors]
    state_set = set(states)
    extensions = {
        spec.state: (".ani" if spec.frame_count > 1 else ".cur")
        for spec in theme.cursors
    }
    fallback_state = "arrow" if "arrow" in state_set else states[0]

    def state_for_role(role: str) -> str:
        state = WINDOWS_ROLE_STATE.get(role, fallback_state)
        return state if state in state_set else fallback_state

    scheme_name = _inf_quote(f"{theme.name} Cursors")
    cur_dir = _inf_quote(f"Cursors\\{theme.directory.name}")

    # The scheme value is the slot list in Windows' fixed role order.
    scheme_paths = [
        f"%10%\\%CUR_DIR%\\%{state_for_role(role)}%"
        for role in WINDOWS_SCHEME_ROLES
    ]
    wreg_lines = [
        'HKCU,"Control Panel\\Cursors",,0x00020000,"%SCHEME_NAME%"',
    ]
    for role in WINDOWS_SCHEME_ROLES + ("Grab", "Pan", "Grabbing"):
        state = state_for_role(role)
        wreg_lines.append(
            f'HKCU,"Control Panel\\Cursors",{role},0x00020000,'
            f'"%10%\\%CUR_DIR%\\%{state}%"'
        )
    wreg_lines.append(
        'HKLM,"SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Runonce\\Setup\\",,,"'
        'rundll32.exe shell32.dll,Control_RunDLL main.cpl @0,1"'
    )

    strings = [
        f'CUR_DIR = "{cur_dir}"',
        f'SCHEME_NAME = "{scheme_name}"',
    ]
    for state in states:
        strings.append(f'{state} = "{state}{extensions[state]}"')
    copy_files = [f"{state}{extensions[state]}" for state in states]

    content = "\n".join(
        [
            "; Auto-generated by tools/build_assets.py (paw-cursor).",
            "; INF layout adapted from ful1e5/clickgen (MIT, https://github.com/ful1e5/clickgen).",
            "",
            "[Version]",
            'signature="$CHICAGO$"',
            "",
            "[DefaultInstall]",
            "CopyFiles = Scheme.Cur",
            "AddReg    = Scheme.Reg,Wreg",
            "",
            "[DestinationDirs]",
            'Scheme.Cur = 10,"%CUR_DIR%"',
            "",
            "[Scheme.Reg]",
            f'HKCU,"Control Panel\\Cursors\\Schemes","%SCHEME_NAME%",,"{",".join(scheme_paths)}"',
            "",
            "[Wreg]",
            *wreg_lines,
            "",
            "[Scheme.Cur]",
            *copy_files,
            "",
            "[Strings]",
            *strings,
            "",
        ]
    )
    path.write_text(content, encoding="utf-16")


def _compose_folder(theme: Theme, folder: Path) -> None:
    folder.mkdir(parents=True)
    shutil.copy2(theme.directory / "paw.json", folder / "paw.json")
    for spec in theme.cursors:
        for scale in SCALES:
            for source in spec.frames_by_scale.get(scale, []):
                shutil.copy2(source, folder / source.name)


def build_theme(source_dir: Path, out_root: Path) -> Path:
    theme = load_theme(source_dir)
    out_root = out_root.resolve()
    out_root.mkdir(parents=True, exist_ok=True)
    theme_out = out_root / theme.directory.name
    if theme_out.exists():
        if theme_out.resolve().parent != out_root:
            raise AssetError(f"拒绝清理意外的输出目录：{theme_out}")
        shutil.rmtree(theme_out)
    theme_out.mkdir()

    cape_folder = theme_out / f"{theme.safe_name}.cape"
    _compose_folder(theme, cape_folder)
    build_mousecape_plist(theme, theme_out / f"{theme.safe_name}.mousecape.cape")
    build_windows_files(theme, theme_out / "windows")
    verify_output(theme_out)
    return theme_out


class VerifyError(Exception):
    pass


def _check(condition: bool, message: str) -> None:
    if not condition:
        raise VerifyError(message)


def _verify_cur_blob(blob: bytes, expected_frames: int, hotspot: Tuple[int, int], label: str) -> List[int]:
    _check(len(blob) >= 6, f"{label}：CUR 文件太短")
    reserved, resource_type, count = struct.unpack_from("<HHH", blob, 0)
    _check(reserved == 0, f"{label}：CUR reserved 非 0")
    _check(resource_type == 2, f"{label}：CUR 类型不是 2")
    _check(count >= 1, f"{label}：CUR 没有图像")
    sizes: List[int] = []
    hx, hy = hotspot
    for index in range(count):
        offset = 6 + index * 16
        _check(offset + 16 <= len(blob), f"{label}：CUR 目录项截断")
        width, height, _colors, _res, hot_x, hot_y, size, data_offset = struct.unpack_from(
            "<BBBBHHII", blob, offset
        )
        width = width or 256
        height = height or 256
        _check(width == height, f"{label}：CUR 图像不是正方形")
        _check(width > 0 and width <= 256, f"{label}：CUR 尺寸无效")
        expected_hx = round(hx * width / POINT_SIZE)
        expected_hy = round(hy * height / POINT_SIZE)
        _check(hot_x == expected_hx and hot_y == expected_hy,
               f"{label}：{width}px 热点是 ({hot_x},{hot_y})，期望 ({expected_hx},{expected_hy})")
        _check(hot_x < width and hot_y < height, f"{label}：热点超出图像")
        _check(size > 0 and data_offset + size <= len(blob), f"{label}：CUR 图像数据越界")
        payload = blob[data_offset:data_offset + size]
        _check(payload.startswith(b"\x89PNG\r\n\x1a\n"), f"{label}：CUR 图像不是 PNG")
        try:
            with Image.open(io.BytesIO(payload)) as image:
                image.verify()
            with Image.open(io.BytesIO(payload)) as image:
                _check(image.size == (width, height),
                       f"{label}：CUR 内 PNG 尺寸 {image.size} 与目录 {width} 不符")
        except VerifyError:
            raise
        except Exception as error:
            raise VerifyError(f"{label}：CUR 内 PNG 无法读取：{error}")
        sizes.append(width)
    return sizes


def _parse_ani(blob: bytes, label: str):
    _check(len(blob) >= 12, f"{label}：ANI 文件太短")
    _check(blob[0:4] == b"RIFF" and blob[8:12] == b"ACON", f"{label}：缺少 RIFF/ACON 头")
    riff_size = struct.unpack_from("<I", blob, 4)[0]
    _check(riff_size + 8 == len(blob), f"{label}：RIFF 长度不符")
    position = 12
    anih = None
    rate: List[int] = []
    icon_blobs: List[bytes] = []
    while position + 8 <= len(blob):
        chunk_id = blob[position:position + 4]
        chunk_size = struct.unpack_from("<I", blob, position + 4)[0]
        payload_start = position + 8
        payload_end = payload_start + chunk_size
        _check(payload_end <= len(blob), f"{label}：{chunk_id!r} 块越界")
        payload = blob[payload_start:payload_end]
        if chunk_id == b"anih":
            _check(len(payload) >= 36, f"{label}：anih 太短")
            anih = struct.unpack_from("<IIIIIIIII", payload, 0)
        elif chunk_id == b"rate":
            _check(len(payload) % 4 == 0, f"{label}：rate 长度不是 4 的倍数")
            rate = list(struct.unpack(f"<{len(payload) // 4}I", payload))
        elif chunk_id == b"LIST":
            _check(payload[:4] == b"fram", f"{label}：LIST 类型不是 fram")
            inner = 4
            while inner + 8 <= len(payload):
                inner_id = payload[inner:inner + 4]
                inner_size = struct.unpack_from("<I", payload, inner + 4)[0]
                inner_start = inner + 8
                inner_end = inner_start + inner_size
                _check(inner_end <= len(payload), f"{label}：fram 子块越界")
                if inner_id == b"icon":
                    icon_blobs.append(payload[inner_start:inner_end])
                inner = inner_end + (inner_size & 1)
        position = payload_end + (chunk_size & 1)
    _check(anih is not None, f"{label}：缺少 anih 块")
    return anih, rate, icon_blobs


def _verify_windows(theme_out: Path, manifest: dict) -> List[str]:
    windows_dir = theme_out / "windows"
    _check(windows_dir.is_dir(), "缺少 windows/ 目录")
    verified: List[str] = []
    for state in sorted(manifest["cursors"]):
        settings = manifest["cursors"][state]
        frames = int(settings["frameCount"])
        hot = settings["hotSpot"]
        hotspot = (int(hot["x"]), int(hot["y"]))
        duration = float(settings["frameDuration"])
        extension = ".ani" if frames > 1 else ".cur"
        path = windows_dir / f"{state}{extension}"
        _check(path.is_file(), f"缺少 Windows 文件 {path.name}")
        blob = path.read_bytes()
        if extension == ".cur":
            sizes = _verify_cur_blob(blob, frames, hotspot, path.name)
            _check(set(sizes) == set(WINDOWS_SIZES), f"{path.name}：尺寸 {sorted(set(sizes))} 不等于 {WINDOWS_SIZES}")
        else:
            anih, rate, icon_blobs = _parse_ani(blob, path.name)
            (cb_size, n_frames, n_steps, _iw, _ih, bits, planes, _speed, flags) = anih
            _check(cb_size == 36, f"{path.name}：anih cbSize 不是 36")
            _check(n_frames == frames and n_steps == frames,
                   f"{path.name}：帧数 {n_frames}/{n_steps}，期望 {frames}")
            _check(bits == 32 and planes == 1, f"{path.name}：位深或平面数无效")
            _check(flags & 1, f"{path.name}：缺少 ICON 标志")
            _check(len(icon_blobs) == frames, f"{path.name}：icon 块数量不符")
            jiffies = max(1, int(round(duration * 60)))
            _check(rate == [jiffies] * frames, f"{path.name}：帧时长 {rate}，期望 {jiffies} jiffies")
            for index, icon in enumerate(icon_blobs):
                sizes = _verify_cur_blob(icon, 1, hotspot, f"{path.name} 第 {index + 1} 帧")
                _check(set(sizes) == set(WINDOWS_SIZES),
                       f"{path.name}：帧尺寸 {sorted(set(sizes))} 不等于 {WINDOWS_SIZES}")
        verified.append(path.name)

    inf_path = windows_dir / "install.inf"
    _check(inf_path.is_file(), "缺少 windows/install.inf")
    inf_text = inf_path.read_text(encoding="utf-16")
    for line in (
        "[Version]",
        'signature="$CHICAGO$"',
        "[DefaultInstall]",
        "CopyFiles = Scheme.Cur",
        "[DestinationDirs]",
        "[Scheme.Reg]",
        "[Wreg]",
        "[Scheme.Cur]",
        "[Strings]",
    ):
        _check(line in inf_text, f"install.inf 缺少 {line}")
    for state in manifest["cursors"]:
        settings = manifest["cursors"][state]
        extension = ".ani" if int(settings["frameCount"]) > 1 else ".cur"
        file_name = f"{state}{extension}"
        _check(file_name in inf_text, f"install.inf 没有引用 {file_name}")
        _check(f"{state} = \"{file_name}\"" in inf_text, f"install.inf Strings 缺少 {state}")
    return verified


def _verify_cape_folder(theme_out: Path) -> Path:
    folders = [p for p in theme_out.iterdir() if p.is_dir() and p.name.endswith(".cape")]
    _check(len(folders) == 1, f"期望 1 个 .cape 目录，实际 {len(folders)} 个")
    folder = folders[0]
    _check((folder / "paw.json").is_file(), f"{folder.name} 缺少 paw.json")
    return folder


def _verify_mousecape(theme_out: Path, manifest: dict) -> Path:
    files = [p for p in theme_out.iterdir() if p.is_file() and p.name.endswith(".cape")]
    _check(len(files) == 1, f"期望 1 个 Mousecape .cape 文件，实际 {len(files)} 个")
    path = files[0]
    try:
        cape = plistlib.loads(path.read_bytes())
    except Exception as error:
        raise VerifyError(f"Mousecape .cape 无法解析：{error}")
    _check(isinstance(cape, dict) and isinstance(cape.get("Cursors"), dict),
           f"{path.name}：缺少 Cursors 字典")
    _check(cape.get("CapeName") == manifest["name"], f"{path.name}：CapeName 不符")
    cursors = cape["Cursors"]
    _check("com.apple.coregraphics.Empty" not in cursors,
           f"{path.name}：不能写入隐藏光标 Empty")
    for state, settings in manifest["cursors"].items():
        frames = int(settings["frameCount"])
        hotspot = (float(settings["hotSpot"]["x"]), float(settings["hotSpot"]["y"]))
        for identifier in MAC_CAPE_IDS[state]:
            _check(identifier in cursors, f"Mousecape .cape 缺少标识符 {identifier}")
            entry = cursors.get(identifier)
            _check(entry.get("FrameCount") == frames, f"{identifier}：FrameCount 不符")
            _check(float(entry.get("FrameDuration", -1)) == float(settings["frameDuration"]),
                   f"{identifier}：FrameDuration 不符")
            _check((float(entry.get("HotSpotX", -1)), float(entry.get("HotSpotY", -1))) == hotspot,
                   f"{identifier}：热点不符")
            _check(entry.get("PointsWide") == 32.0 and entry.get("PointsHigh") == 32.0,
                   f"{identifier}：画布不是 32×32 pt")
            reps = entry.get("Representations")
            _check(isinstance(reps, list) and reps, f"{identifier}：缺少 Representations")
            for rep in reps:
                _check(isinstance(rep, bytes), f"{identifier}：表示不是 PNG 数据")
                try:
                    with Image.open(io.BytesIO(rep)) as image:
                        image.verify()
                    with Image.open(io.BytesIO(rep)) as image:
                        _check(image.width in (32, 64, 160, 320),
                               f"{identifier}：表示尺寸 {image.width} 不受支持")
                        expected_height = image.width * frames
                        _check(image.height == expected_height,
                               f"{identifier}：精灵图 {image.size} 期望高度 {expected_height}")
                except VerifyError:
                    raise
                except Exception as error:
                    raise VerifyError(f"{identifier}：表示 PNG 无法读取：{error}")
    return path


def verify_output(
    theme_out: Path,
    max_bytes: int = MAX_PLATFORM_BYTES,
    max_total_bytes: int = MAX_TOTAL_BYTES,
) -> dict:
    theme_out = theme_out.resolve()
    _check(theme_out.is_dir(), f"输出目录不存在：{theme_out}")
    cape_folder = _verify_cape_folder(theme_out)
    try:
        manifest = json.loads((cape_folder / "paw.json").read_text(encoding="utf-8"))
    except Exception as error:
        raise VerifyError(f"无法读取 {cape_folder.name}/paw.json：{error}")
    _check(isinstance(manifest, dict) and isinstance(manifest.get("cursors"), dict)
           and manifest["cursors"], f"{cape_folder.name}/paw.json 无效")
    mousecape_path = _verify_mousecape(theme_out, manifest)
    windows_files = _verify_windows(theme_out, manifest)
    all_files = [p for p in theme_out.rglob("*") if p.is_file()]
    total_bytes = sum(p.stat().st_size for p in all_files)
    mac_files = [
        p for p in cape_folder.rglob("*") if p.is_file()
    ]
    mac_bytes = sum(p.stat().st_size for p in mac_files)
    mousecape_bytes = mousecape_path.stat().st_size
    windows_dir = theme_out / "windows"
    windows_bytes = sum(
        p.stat().st_size for p in windows_dir.rglob("*") if p.is_file()
    )
    _check(mac_bytes <= max_bytes,
           f"Mac .cape 文件夹 {mac_bytes} 字节，超过上限 {max_bytes} 字节")
    _check(mousecape_bytes <= max_bytes,
           f"Mousecape .cape 文件 {mousecape_bytes} 字节，超过上限 {max_bytes} 字节")
    _check(windows_bytes <= max_bytes,
           f"Windows 文件夹 {windows_bytes} 字节，超过上限 {max_bytes} 字节")
    _check(total_bytes <= max_total_bytes,
           f"输出总和 {total_bytes} 字节，超过上限 {max_total_bytes} 字节")
    return {
        "cape_folder": cape_folder,
        "mousecape": mousecape_path,
        "windows_files": windows_files,
        "total_bytes": total_bytes,
        "mac_bytes": mac_bytes,
        "mousecape_bytes": mousecape_bytes,
        "windows_bytes": windows_bytes,
        "file_count": len(all_files),
    }


def main(argv: Optional[Sequence[str]] = None) -> int:
    parser = argparse.ArgumentParser(description="生成一套猫爪的 Mac .cape 与 Windows 光标")
    parser.add_argument("theme", help="art/<猫爪名>/ 文件夹")
    parser.add_argument("--out", default="build", help="输出根目录（默认 build/）")
    parser.add_argument("--verify", action="store_true",
                        help="只验证已有的 build/<主题名>/ 输出目录；此时 theme 传输出目录")
    args = parser.parse_args(argv)
    try:
        if args.verify:
            verify_path = Path(args.theme)
            if verify_path.is_dir():
                entries = list(verify_path.iterdir())
                has_cape = any(entry.name.endswith(".cape") for entry in entries)
                subdirs = [entry for entry in entries if entry.is_dir()]
                if not has_cape and len(subdirs) == 1:
                    verify_path = subdirs[0]
            result = verify_output(verify_path)
            theme_out = verify_path.resolve()
        else:
            theme_out = build_theme(Path(args.theme), Path(args.out))
            result = verify_output(theme_out)
        print(f"输出：{theme_out}")
        print(f"Mac .cape 目录：{result['cape_folder']}")
        print(f"Mousecape .cape：{result['mousecape']}")
        print(f"Windows 文件：{', '.join(result['windows_files'])} + install.inf")
        print(f"校验通过：{result['file_count']} 个文件，共 {result['total_bytes']} 字节"
              f"（Mac .cape 文件夹 {result['mac_bytes']} / Mousecape "
              f"{result['mousecape_bytes']} / Windows {result['windows_bytes']} 字节，"
              f"各项上限 {MAX_PLATFORM_BYTES} 字节，总和上限 {MAX_TOTAL_BYTES} 字节）")
        return 0
    except (AssetError, VerifyError) as error:
        print(f"错误：{error}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
