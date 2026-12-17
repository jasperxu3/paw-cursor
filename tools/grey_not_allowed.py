#!/usr/bin/env python3
"""Grey the cat paw in the `not-allowed` cursor while keeping the red sign.

Rules:
- SVG: everything before `<!-- Prohibition sign -->` is the paw; every hex
  fill/stroke/stop-color in that prefix is converted to Rec.709 grey.  In the
  rotated prohibition-sign group, the main sign path (`fill="#DE3E37"`) is
  left byte-for-byte unchanged, while any `fill="none"` isolation stroke is
  greyed with the same formula.
- PNG: the prohibition sign geometry is parsed from each skin's SVG.  In
  32x32 coordinates with the sign rotated -45 degrees around (22.8, 22.8),
  pixels inside the main sign's fill union its main stroke keep their original
  RGBA values: the annulus
  (`3.95 - w_main/2 <= r <= 6.3 + w_main/2`) and the slash
  (`r <= 3.95 + w_main/2` and `|y'| <= 1.05 + w_main/2`), with no extra AA
  margin.  Pixel centres decide the boundary; pixels outside the zone,
  including isolation strokes, the two cutouts and edge antialiasing, are
  converted to Rec.709 grey with alpha unchanged.
- Processing is idempotent, and PNG output is deterministic RGBA with a
  filter-0 scanline stream + zlib level 9 so embedded Windows sizes stay small.

Usage:
    tools/.venv/bin/python tools/grey_not_allowed.py
    tools/.venv/bin/python tools/grey_not_allowed.py art/orange art/black
"""

from __future__ import annotations

import argparse
import re
import struct
import sys
import zlib
from dataclasses import dataclass
from pathlib import Path
from typing import Iterable, List, Sequence, Tuple

from PIL import Image

TOOLS_DIR = Path(__file__).resolve().parent
REPO_ROOT = TOOLS_DIR.parent

SKINS = (
    "orange",
    "black",
    "calico",
    "tuxedo",
    "blue-white",
    "white",
    "silver-tabby",
    "siamese",
)
SCALES = (1, 2, 5, 10)
POINT_SIZE = 32

PROHIBITION_COMMENT = "<!-- Prohibition sign -->"
_SIGN_GROUP = re.compile(
    r'<g\s+transform="rotate\(\s*-45\s+22\.8\s+22\.8\s*\)">'
)
_SIGN_GROUP_FULL = re.compile(
    r'<g\s+transform="rotate\(\s*-45\s+22\.8\s+22\.8\s*\)"\s*>(.*?)</g>',
    re.S,
)

# Prohibition sign geometry defaults in 32x32 coordinates.  All 8 built-in
# SVGs use rotate(-45 22.8 22.8), a 6.3-radius circle and a 1.02 main stroke;
# the two cutout chords sit at y=21.75 and y=23.85, so the slash is 2.1 wide
# (half-width 1.05).  The main stroke width is parsed from each skin's SVG.
DEFAULT_CENTER = (22.8, 22.8)
DEFAULT_RADIUS = 6.3
DEFAULT_INNER_RADIUS = 3.95
DEFAULT_SLASH_HALF_WIDTH = 1.05
DEFAULT_MAIN_STROKE_WIDTH = 1.02
SQRT1_2 = 2**0.5 / 2.0

PNG_SIGNATURE = b"\x89PNG\r\n\x1a\n"
_COLOR_ATTR = re.compile(
    r'(\b(?:fill|stroke|stop-color)\s*=\s*")(#[0-9A-Fa-f]{6})(")'
)
_PATH_TAG = re.compile(r"<path\b[^>]*>")
_CIRCLE_PATH = re.compile(
    r"M\s+([0-9.]+)\s+([0-9.]+)\s+A\s+([0-9.]+)\s+([0-9.]+)\s+0\s+1\s+1"
)


def _attr(tag: str, name: str) -> str | None:
    double_quoted = re.search(rf'\b{name}\s*=\s*"([^"]*)"', tag)
    if double_quoted:
        return double_quoted.group(1)
    single_quoted = re.search(rf"\b{name}\s*=\s*'([^']*)'", tag)
    return single_quoted.group(1) if single_quoted else None


@dataclass(frozen=True)
class IsolationStroke:
    stroke: str | None
    stroke_width: float


@dataclass(frozen=True)
class ProhibitionSign:
    center_x: float
    center_y: float
    radius: float
    inner_radius: float
    slash_half_width: float
    main_stroke_width: float
    main_path: str
    isolation_strokes: Tuple[IsolationStroke, ...]

    @property
    def center(self) -> Tuple[float, float]:
        return (self.center_x, self.center_y)

    @property
    def main_stroke_half(self) -> float:
        return self.main_stroke_width / 2.0

    @property
    def ring_inner_radius(self) -> float:
        return self.inner_radius - self.main_stroke_half

    @property
    def ring_outer_radius(self) -> float:
        return self.radius + self.main_stroke_half

    @property
    def slash_radius(self) -> float:
        return self.inner_radius + self.main_stroke_half

    @property
    def slash_keep_half_width(self) -> float:
        return self.slash_half_width + self.main_stroke_half


DEFAULT_SIGN = ProhibitionSign(
    center_x=DEFAULT_CENTER[0],
    center_y=DEFAULT_CENTER[1],
    radius=DEFAULT_RADIUS,
    inner_radius=DEFAULT_INNER_RADIUS,
    slash_half_width=DEFAULT_SLASH_HALF_WIDTH,
    main_stroke_width=DEFAULT_MAIN_STROKE_WIDTH,
    main_path="",
    isolation_strokes=(),
)


def grey_value(r: int, g: int, b: int) -> int:
    """Rec.709 luminance rounded half up to an 8-bit value."""
    return int(0.2126 * r + 0.7152 * g + 0.0722 * b + 0.5)


def rgb_to_grey(rgb: Tuple[int, int, int]) -> Tuple[int, int, int]:
    value = grey_value(*rgb)
    return (value, value, value)


def _grey_hex(match: re.Match[str]) -> str:
    hex_value = match.group(2).lstrip("#")
    r = int(hex_value[0:2], 16)
    g = int(hex_value[2:4], 16)
    b = int(hex_value[4:6], 16)
    value = grey_value(r, g, b)
    return f"{match.group(1)}#{value:02X}{value:02X}{value:02X}{match.group(3)}"


def split_svg(svg_text: str) -> Tuple[str, str]:
    """Return (paw_prefix, sign_suffix).

    The orange SVG marks the sign with `<!-- Prohibition sign -->`; the other
    built-in SVGs omit that comment, so fall back to the rotated sign group.
    """
    index = svg_text.find(PROHIBITION_COMMENT)
    if index == -1:
        group = _SIGN_GROUP.search(svg_text)
        if group is None:
            raise ValueError("SVG has no Prohibition sign comment or sign group")
        index = group.start()
    return svg_text[:index], svg_text[index:]


def grey_svg_text(svg_text: str) -> str:
    """Grey the paw and isolation strokes; keep the main sign path unchanged."""
    paw, suffix = split_svg(svg_text)
    grey_paw = _COLOR_ATTR.sub(_grey_hex, paw)
    return grey_paw + _grey_sign_isolation_strokes(suffix)


def _grey_sign_isolation_strokes(suffix: str) -> str:
    group = _SIGN_GROUP_FULL.search(suffix)
    if group is None:
        return suffix

    def replace_path(match: re.Match[str]) -> str:
        tag = match.group(0)
        fill = _attr(tag, "fill")
        if fill is None or fill.upper() == "#DE3E37":
            return tag
        if fill.lower() == "none":
            return _COLOR_ATTR.sub(_grey_hex, tag)
        return tag

    greyed_content = _PATH_TAG.sub(replace_path, group.group(1))
    return suffix[: group.start(1)] + greyed_content + suffix[group.end(1) :]


def parse_prohibition_sign(svg_text: str) -> ProhibitionSign:
    """Parse the rotated sign group: main path, stroke width and isolations."""
    _, suffix = split_svg(svg_text)
    group = _SIGN_GROUP_FULL.search(suffix)
    if group is None:
        raise ValueError("prohibition sign has no rotated sign group")

    main_tag: str | None = None
    isolations: List[IsolationStroke] = []
    for tag in _PATH_TAG.findall(group.group(1)):
        fill = _attr(tag, "fill")
        if fill is not None and fill.upper() == "#DE3E37":
            if main_tag is not None:
                raise ValueError("prohibition sign has multiple main paths")
            main_tag = tag
        elif fill is not None and fill.lower() == "none":
            width_text = _attr(tag, "stroke-width")
            if width_text is None:
                raise ValueError("isolation stroke path has no stroke-width")
            isolations.append(
                IsolationStroke(
                    stroke=_attr(tag, "stroke"),
                    stroke_width=float(width_text),
                )
            )
    if main_tag is None:
        raise ValueError('prohibition sign has no main path with fill="#DE3E37"')

    width_text = _attr(main_tag, "stroke-width")
    if width_text is None:
        raise ValueError("prohibition sign main path has no stroke-width")
    circle = _CIRCLE_PATH.search(main_tag)
    if circle is None:
        raise ValueError("prohibition sign main path has no circular outline")
    start_x = float(circle.group(1))
    start_y = float(circle.group(2))
    radius = float(circle.group(3))
    return ProhibitionSign(
        center_x=start_x + radius,
        center_y=start_y,
        radius=radius,
        inner_radius=DEFAULT_INNER_RADIUS,
        slash_half_width=DEFAULT_SLASH_HALF_WIDTH,
        main_stroke_width=float(width_text),
        main_path=main_tag,
        isolation_strokes=tuple(isolations),
    )


def svg_prohibition_geometry(svg_text: str) -> Tuple[float, float, float, float]:
    """Parse (center_x, center_y, radius, stroke_half) from the sign suffix."""
    sign = parse_prohibition_sign(svg_text)
    return sign.center_x, sign.center_y, sign.radius, sign.main_stroke_half


def prohibition_keep_radius(svg_text: str) -> Tuple[float, float, float]:
    """Return (center_x, center_y, ring_outer_radius) for compatibility."""
    sign = parse_prohibition_sign(svg_text)
    if (sign.center_x, sign.center_y) != DEFAULT_CENTER or (
        sign.main_stroke_width != DEFAULT_MAIN_STROKE_WIDTH
    ):
        print(
            "note: prohibition sign geometry differs from defaults; using SVG: "
            f"centre=({sign.center_x:g}, {sign.center_y:g}), "
            f"main_stroke_width={sign.main_stroke_width:g}",
            file=sys.stderr,
        )
    return sign.center_x, sign.center_y, sign.ring_outer_radius


def in_prohibition_zone(
    x: int,
    y: int,
    scale: int,
    sign: ProhibitionSign = DEFAULT_SIGN,
) -> bool:
    """Whether pixel centre (x, y) lies in the main sign's fill union stroke.

    The zone is the annulus ``3.95 - w_main/2 <= r <= 6.3 + w_main/2`` plus
    the slash band ``r <= 3.95 + w_main/2`` and ``|y'| <= 1.05 + w_main/2``
    in the sign's local frame rotated -45 degrees around ``sign.center``.
    There is no extra AA margin.
    """
    point_x = (x + 0.5) / scale
    point_y = (y + 0.5) / scale
    dx = point_x - sign.center_x
    dy = point_y - sign.center_y
    distance_squared = dx * dx + dy * dy
    ring_inner = sign.ring_inner_radius
    ring_outer = sign.ring_outer_radius
    if ring_inner * ring_inner <= distance_squared <= ring_outer * ring_outer:
        return True
    slash_radius = sign.slash_radius
    if distance_squared <= slash_radius * slash_radius:
        # Inverse of SVG rotate(-45 center): local y' = (dx + dy) / sqrt(2).
        local_y = (dx + dy) * SQRT1_2
        return abs(local_y) <= sign.slash_keep_half_width
    return False


def in_prohibition_hollow(
    x: int,
    y: int,
    scale: int,
    sign: ProhibitionSign = DEFAULT_SIGN,
) -> bool:
    """Whether pixel (x, y) lies in one of the two sign cutouts.

    A cutout is a point inside the sign circle that is outside the protected
    shape: ``r < 3.95 - w_main/2`` and ``|y'| > 1.05 + w_main/2``.
    """
    point_x = (x + 0.5) / scale
    point_y = (y + 0.5) / scale
    dx = point_x - sign.center_x
    dy = point_y - sign.center_y
    ring_inner = sign.ring_inner_radius
    if dx * dx + dy * dy >= ring_inner * ring_inner:
        return False
    local_y = (dx + dy) * SQRT1_2
    return abs(local_y) > sign.slash_keep_half_width


def grey_png_image(
    image: Image.Image,
    sign: ProhibitionSign = DEFAULT_SIGN,
) -> Image.Image:
    """Return an RGBA copy with the sign shape intact and everything else grey."""
    rgba = image.convert("RGBA")
    width, height = rgba.size
    if width != height or width % POINT_SIZE != 0:
        raise ValueError(f"unexpected not-allowed image size: {width}x{height}")
    scale = width // POINT_SIZE
    source = rgba.load()
    result = Image.new("RGBA", (width, height))
    target = result.load()
    for y in range(height):
        for x in range(width):
            r, g, b, a = source[x, y]
            if in_prohibition_zone(x, y, scale, sign):
                target[x, y] = (r, g, b, a)
            else:
                value = grey_value(r, g, b)
                target[x, y] = (value, value, value, a)
    return result


def _png_chunk(kind: bytes, payload: bytes) -> bytes:
    checksum = zlib.crc32(kind + payload) & 0xFFFFFFFF
    return struct.pack(">I", len(payload)) + kind + payload + struct.pack(">I", checksum)


def encode_png_rgba(image: Image.Image) -> bytes:
    """Deterministic PNG encoder (RGBA, filter 0, zlib level 9)."""
    rgba = image.convert("RGBA")
    width, height = rgba.size
    pixels = rgba.tobytes()
    stride = width * 4
    raw = bytearray()
    for y in range(height):
        raw.append(0)
        raw.extend(pixels[y * stride : (y + 1) * stride])
    header = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    compressed = zlib.compress(bytes(raw), 9)
    return (
        PNG_SIGNATURE
        + _png_chunk(b"IHDR", header)
        + _png_chunk(b"IDAT", compressed)
        + _png_chunk(b"IEND", b"")
    )


def process_svg(path: Path) -> None:
    original = path.read_text(encoding="utf-8")
    updated = grey_svg_text(original)
    if updated != original:
        path.write_text(updated, encoding="utf-8")


def process_png(
    path: Path,
    sign: ProhibitionSign = DEFAULT_SIGN,
) -> None:
    with Image.open(path) as image:
        processed = grey_png_image(image, sign=sign)
    data = encode_png_rgba(processed)
    if path.read_bytes() != data:
        path.write_bytes(data)


def process_skin(skin_dir: Path) -> None:
    skin_dir = Path(skin_dir)
    svg_path = skin_dir / "not-allowed.svg"
    svg_text = svg_path.read_text(encoding="utf-8")
    sign = parse_prohibition_sign(svg_text)
    process_svg(svg_path)
    for scale in SCALES:
        png_path = skin_dir / f"not-allowed@{scale}x.png"
        if not png_path.is_file():
            raise FileNotFoundError(f"missing {png_path}")
        process_png(png_path, sign=sign)


def resolve_skin_dirs(args: Sequence[str]) -> List[Path]:
    if args:
        dirs = [Path(arg) for arg in args]
    else:
        dirs = [REPO_ROOT / "art" / skin for skin in SKINS]
    for directory in dirs:
        if not (directory / "not-allowed.svg").is_file():
            raise FileNotFoundError(f"{directory} has no not-allowed.svg")
    return dirs


def main(argv: Iterable[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description="Grey the cat paw in not-allowed cursors (8 built-in skins by default)."
    )
    parser.add_argument(
        "skins",
        nargs="*",
        help="skin directories (default: all 8 built-in art/<skin> directories)",
    )
    options = parser.parse_args(list(argv) if argv is not None else None)
    for directory in resolve_skin_dirs(options.skins):
        process_skin(directory)
        print(f"processed {directory}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
