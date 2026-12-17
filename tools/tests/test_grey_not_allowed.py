import re
import shutil
import sys
import tempfile
import unittest
from pathlib import Path

from PIL import Image

TOOLS_DIR = Path(__file__).resolve().parents[1]
REPO_ROOT = TOOLS_DIR.parent
sys.path.insert(0, str(TOOLS_DIR))

import grey_not_allowed as grey  # noqa: E402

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
HEX_COLOR = re.compile(r"#([0-9A-Fa-f]{6})\b")


def copy_not_allowed_files(source: Path, destination: Path) -> None:
    destination.mkdir(parents=True, exist_ok=True)
    for name in ["not-allowed.svg"] + [
        f"not-allowed@{scale}x.png" for scale in SCALES
    ]:
        shutil.copy2(source / name, destination / name)


class GreyNotAllowedTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)

    def tearDown(self):
        self.tmp.cleanup()

    def test_rec709_grey_value_and_rounding(self):
        self.assertEqual(grey.grey_value(0, 0, 0), 0)
        self.assertEqual(grey.grey_value(255, 255, 255), 255)
        self.assertEqual(grey.grey_value(255, 0, 0), 54)
        self.assertEqual(grey.grey_value(0, 255, 0), 182)
        self.assertEqual(grey.grey_value(0, 0, 255), 18)
        self.assertEqual(grey.grey_value(222, 62, 55), 96)  # #DE3E37 -> 96 (half up)
        for value in range(256):
            self.assertEqual(grey.grey_value(value, value, value), value)

    def test_png_greys_paw_and_preserves_sign_and_alpha(self):
        scale = 5
        size = 32 * scale
        source = Image.new("RGBA", (size, size))
        pixels = source.load()
        sign = grey.DEFAULT_SIGN
        for y in range(size):
            for x in range(size):
                if grey.in_prohibition_zone(x, y, scale, sign):
                    # Colourful pixels in the protected prohibition-sign zone.
                    pixels[x, y] = (222, 62, 55, 255)
                elif (x + y) % 5 == 0:
                    pixels[x, y] = (250, 120, 10, 255)
                elif (x + y) % 7 == 0:
                    pixels[x, y] = (12, 200, 240, 123)
                else:
                    pixels[x, y] = (0, 255, 0, 0)

        processed = grey.grey_png_image(source, sign=sign)
        result = processed.load()
        original = source.load()
        inside_count = 0
        outside_count = 0
        for y in range(size):
            for x in range(size):
                r, g, b, a = result[x, y]
                if grey.in_prohibition_zone(x, y, scale, sign):
                    self.assertEqual((r, g, b, a), original[x, y])
                    inside_count += 1
                else:
                    self.assertLessEqual(max(r, g, b) - min(r, g, b), 1)
                    self.assertEqual(a, original[x, y][3])
                    outside_count += 1
        self.assertGreater(inside_count, 0)
        self.assertGreater(outside_count, 0)

    def test_existing_skins_png_grey_outside_sign_and_preserve_inside(self):
        for skin in SKINS:
            source_dir = REPO_ROOT / "art" / skin
            original_svg = (source_dir / "not-allowed.svg").read_text(encoding="utf-8")
            sign = grey.parse_prohibition_sign(original_svg)
            for scale in SCALES:
                name = f"not-allowed@{scale}x.png"
                with Image.open(source_dir / name) as before_image:
                    before = before_image.convert("RGBA")
                    after = grey.grey_png_image(before_image, sign=sign)
                before_pixels = before.load()
                after_pixels = after.load()
                size = 32 * scale
                for y in range(size):
                    for x in range(size):
                        before_rgba = before_pixels[x, y]
                        after_rgba = after_pixels[x, y]
                        if grey.in_prohibition_zone(x, y, scale, sign):
                            self.assertEqual(
                                after_rgba,
                                before_rgba,
                                f"{skin}/{name} ({x}, {y})",
                            )
                        else:
                            r, g, b, a = after_rgba
                            self.assertLessEqual(
                                max(r, g, b) - min(r, g, b),
                                1,
                                f"{skin}/{name} ({x}, {y})",
                            )
                            self.assertEqual(a, before_rgba[3])

    def test_processed_skins_have_no_colour_outside_sign(self):
        for skin in SKINS:
            source_dir = REPO_ROOT / "art" / skin
            svg_text = (source_dir / "not-allowed.svg").read_text(encoding="utf-8")
            sign = grey.parse_prohibition_sign(svg_text)
            for scale in SCALES:
                path = source_dir / f"not-allowed@{scale}x.png"
                with Image.open(path) as image:
                    rgba = image.convert("RGBA")
                pixels = rgba.load()
                size = 32 * scale
                for y in range(size):
                    for x in range(size):
                        if grey.in_prohibition_zone(x, y, scale, sign):
                            continue
                        r, g, b, _a = pixels[x, y]
                        self.assertLessEqual(
                            max(r, g, b) - min(r, g, b),
                                1,
                                f"{skin}/{path.name} ({x}, {y})",
                            )

    def test_processed_10x_hollow_areas_have_no_colour(self):
        scale = max(SCALES)
        for skin in SKINS:
            source_dir = REPO_ROOT / "art" / skin
            svg_text = (source_dir / "not-allowed.svg").read_text(encoding="utf-8")
            sign = grey.parse_prohibition_sign(svg_text)
            path = source_dir / f"not-allowed@{scale}x.png"
            with Image.open(path) as image:
                rgba = image.convert("RGBA")
            pixels = rgba.load()
            size = 32 * scale
            hollow_count = 0
            for y in range(size):
                for x in range(size):
                    if not grey.in_prohibition_hollow(x, y, scale, sign):
                        continue
                    hollow_count += 1
                    r, g, b, _a = pixels[x, y]
                    self.assertLessEqual(
                        max(r, g, b) - min(r, g, b),
                        1,
                        f"{skin}/{path.name} hollow ({x}, {y})",
                    )
            self.assertGreater(hollow_count, 0, skin)

    def test_svg_prohibition_suffix_is_unchanged_and_paw_is_grey(self):
        for skin in SKINS:
            path = REPO_ROOT / "art" / skin / "not-allowed.svg"
            original = path.read_text(encoding="utf-8")
            paw, suffix = grey.split_svg(original)
            processed = grey.grey_svg_text(original)
            processed_paw, processed_suffix = grey.split_svg(processed)
            self.assertEqual(processed_suffix, suffix, skin)
            self.assertIn('fill="#DE3E37"', processed_suffix)
            for match in HEX_COLOR.finditer(processed_paw):
                value = match.group(1)
                self.assertEqual(value[0:2], value[2:4], f"{skin}: #{value}")
                self.assertEqual(value[2:4], value[4:6], f"{skin}: #{value}")
            self.assertNotIn("<!-- Prohibition sign -->", processed_paw)
            self.assertIn("#DE3E37", suffix)

    def test_svg_greys_isolation_strokes_and_keeps_main_path(self):
        main_path = (
            '<path d="M 16.500 22.800 A 6.300 6.300 0 1 1 29.100 22.800 '
            'A 6.300 6.300 0 1 1 16.500 22.800 Z M 26.608 21.750 '
            'A 3.950 3.950 0 0 0 18.992 21.750 Z M 18.992 23.850 '
            'A 3.950 3.950 0 0 0 26.608 23.850 Z" fill="#DE3E37" '
            'fill-rule="evenodd" stroke="#3A2419" stroke-width="1.02" '
            'stroke-linejoin="round"/>'
        )
        isolation_path = (
            '<path d="M 16.500 22.800 A 6.300 6.300 0 1 1 29.100 22.800 '
            'A 6.300 6.300 0 1 1 16.500 22.800 Z M 26.608 21.750 '
            'A 3.950 3.950 0 0 0 18.992 21.750 Z M 18.992 23.850 '
            'A 3.950 3.950 0 0 0 26.608 23.850 Z" fill="none" '
            'stroke="#EDE0D0" stroke-width="1.95" stroke-linejoin="round" '
            'opacity="0.68"/>'
        )
        svg_text = (
            '<svg xmlns="http://www.w3.org/2000/svg">\n'
            '  <rect x="0" y="0" width="32" height="32" fill="#FEA846"/>\n'
            '  <!-- Prohibition sign -->\n'
            '  <g transform="rotate(-45 22.8 22.8)">\n'
            f"    {isolation_path}\n"
            f"    {main_path}\n"
            "  </g>\n"
            "</svg>\n"
        )
        processed = grey.grey_svg_text(svg_text)
        self.assertIn(main_path, processed)
        self.assertEqual(processed.count(main_path), 1)
        expected_isolation = isolation_path.replace('stroke="#EDE0D0"', 'stroke="#E2E2E2"')
        self.assertIn(expected_isolation, processed)
        self.assertIn('fill="#B3B3B3"', processed)
        self.assertNotIn("#EDE0D0", processed)
        self.assertEqual(grey.grey_svg_text(processed), processed)

    def test_builtin_skins_have_expected_isolation_strokes(self):
        expected = {
            "orange": [],
            "black": [("#E6E6EE", 1.95)],
            "calico": [],
            "tuxedo": [("#E8E8EE", 1.95)],
            "blue-white": [],
            "white": [],
            "silver-tabby": [],
            "siamese": [("#EDE0D0", 1.95)],
        }
        for skin in SKINS:
            path = REPO_ROOT / "art" / skin / "not-allowed.svg"
            text = path.read_text(encoding="utf-8")
            sign = grey.parse_prohibition_sign(text)
            self.assertEqual(
                len(sign.isolation_strokes), len(expected[skin]), skin
            )
            for index, (color, width) in enumerate(expected[skin]):
                # The art has already been greyed, so check the isolation
                # stroke equals the Rec.709 grey of its original colour.
                expected_value = grey.grey_value(
                    int(color[1:3], 16), int(color[3:5], 16), int(color[5:7], 16)
                )
                expected_grey = f"#{expected_value:02X}{expected_value:02X}{expected_value:02X}"
                stroke = sign.isolation_strokes[index].stroke
                self.assertEqual(stroke, expected_grey, skin)
                self.assertAlmostEqual(
                    sign.isolation_strokes[index].stroke_width, width, msg=skin
                )
        # The original isolation-stroke colours convert to grey via Rec.709.
        def expected_grey_hex(color):
            value = grey.grey_value(
                int(color[1:3], 16), int(color[3:5], 16), int(color[5:7], 16)
            )
            return f"#{value:02X}{value:02X}{value:02X}"

        greyed_colors = {
            color: expected_grey_hex(color)
            for colors in expected.values()
            for color, _width in colors
        }
        self.assertEqual(greyed_colors["#EDE0D0"], "#E2E2E2")
        self.assertEqual(greyed_colors["#E6E6EE"], "#E7E7E7")
        self.assertEqual(greyed_colors["#E8E8EE"], "#E8E8E8")

    def test_svg_geometry_matches_builtin_skins(self):
        for skin in SKINS:
            path = REPO_ROOT / "art" / skin / "not-allowed.svg"
            text = path.read_text(encoding="utf-8")
            sign = grey.parse_prohibition_sign(text)
            center_x, center_y, radius, stroke_half = grey.svg_prohibition_geometry(text)
            self.assertAlmostEqual(center_x, 22.8, msg=skin)
            self.assertAlmostEqual(center_y, 22.8, msg=skin)
            self.assertAlmostEqual(radius, 6.3, msg=skin)
            self.assertAlmostEqual(stroke_half, 0.51, msg=skin)
            self.assertAlmostEqual(sign.main_stroke_width, 1.02, msg=skin)
            self.assertAlmostEqual(sign.ring_inner_radius, 3.95 - 0.51, msg=skin)
            self.assertAlmostEqual(sign.ring_outer_radius, 6.3 + 0.51, msg=skin)
            self.assertAlmostEqual(sign.slash_radius, 3.95 + 0.51, msg=skin)
            self.assertAlmostEqual(
                sign.slash_keep_half_width, 1.05 + 0.51, msg=skin
            )
            # No extra 0.5-unit margin: pixel centre 6.95 units out is grey,
            # while 6.75 units out is still inside the main stroke.
            self.assertFalse(grey.in_prohibition_zone(297, 227, 10, sign), skin)
            self.assertTrue(grey.in_prohibition_zone(295, 227, 10, sign), skin)
            keep_x, keep_y, keep_radius = grey.prohibition_keep_radius(text)
            self.assertAlmostEqual(keep_x, 22.8, msg=skin)
            self.assertAlmostEqual(keep_y, 22.8, msg=skin)
            self.assertAlmostEqual(keep_radius, 6.81, msg=skin)
            suffix = grey.split_svg(text)[1]
            self.assertIn("A 3.950 3.950", suffix, skin)
            self.assertIn("26.608 21.750", suffix, skin)
            self.assertIn("18.992 23.850", suffix, skin)
            # The two cutout chords are at y=21.75 and y=23.85, so the slash
            # is 2.1 wide (half-width 1.05).
            self.assertAlmostEqual(
                (23.85 - 21.75) / 2.0, grey.DEFAULT_SLASH_HALF_WIDTH, msg=skin
            )

    def test_skin_processing_is_idempotent(self):
        for skin in SKINS:
            working = self.root / skin
            copy_not_allowed_files(REPO_ROOT / "art" / skin, working)
            grey.process_skin(working)
            first = {
                path.name: path.read_bytes()
                for path in sorted(working.iterdir())
            }
            grey.process_skin(working)
            second = {
                path.name: path.read_bytes()
                for path in sorted(working.iterdir())
            }
            self.assertEqual(first, second, skin)
            # Re-greying in memory is also a fixed point.
            svg_path = working / "not-allowed.svg"
            svg_text = svg_path.read_text(encoding="utf-8")
            self.assertEqual(grey.grey_svg_text(svg_text), svg_text)


if __name__ == "__main__":
    unittest.main()
