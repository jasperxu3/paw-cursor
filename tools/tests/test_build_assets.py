import io
import hashlib
import json
import plistlib
import struct
import sys
import tempfile
import unittest
from pathlib import Path

from PIL import Image

TOOLS_DIR = Path(__file__).resolve().parents[1]
REPO_ROOT = TOOLS_DIR.parent
sys.path.insert(0, str(TOOLS_DIR))

import build_assets  # noqa: E402


def write_png(path: Path, size: int, color) -> None:
    image = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    if color is not None:
        image.paste(color, (0, 0, size, size))
    path.parent.mkdir(parents=True, exist_ok=True)
    image.save(path, "PNG")


def make_synthetic_theme(root: Path, manifest: dict, states: dict) -> Path:
    theme_dir = root / "synthetic"
    theme_dir.mkdir(parents=True)
    (theme_dir / "paw.json").write_text(
        json.dumps({"name": "测试爪", "cursors": manifest}, ensure_ascii=False),
        encoding="utf-8",
    )
    for state, spec in states.items():
        frames = spec.get("frames", 1)
        for scale in spec.get("scales", (1, 2)):
            pixels = 32 * scale
            for frame_index in range(frames):
                color = spec.get("colors", [(255, 0, 0, 255)])[frame_index % len(spec.get("colors", [(255, 0, 0, 255)]))]
                if frames == 1:
                    name = f"{state}@{scale}x.png"
                else:
                    name = f"{state}-{frame_index + 1:02d}@{scale}x.png"
                write_png(theme_dir / name, pixels, color)
    return theme_dir


class BuildAssetsTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        self.manifest = {
            "arrow": {"hotSpot": {"x": 3, "y": 5}, "frameCount": 1, "frameDuration": 0},
            "wait": {"hotSpot": {"x": 16, "y": 16}, "frameCount": 2, "frameDuration": 0.25},
        }
        self.specs = {
            "arrow": {"frames": 1, "scales": (1, 2), "colors": [(255, 0, 0, 255)]},
            "wait": {
                "frames": 2,
                "scales": (1, 2),
                "colors": [(255, 0, 0, 255), (0, 0, 255, 255)],
            },
        }
        self.theme = make_synthetic_theme(self.root / "art", self.manifest, self.specs)
        self.out_root = self.root / "out"
        self.theme_out = build_assets.build_theme(self.theme, self.out_root)

    def tearDown(self):
        self.tmp.cleanup()

    def test_output_layout_and_mac_cape_folder(self):
        self.assertEqual(self.theme_out.resolve(), (self.out_root / "synthetic").resolve())
        cape_folders = [p for p in self.theme_out.iterdir() if p.is_dir() and p.name.endswith(".cape")]
        self.assertEqual(len(cape_folders), 1)
        folder = cape_folders[0]
        self.assertTrue((folder / "paw.json").is_file())
        copy_manifest = json.loads((folder / "paw.json").read_text(encoding="utf-8"))
        self.assertEqual(copy_manifest, json.loads((self.theme / "paw.json").read_text(encoding="utf-8")))
        for name in (
            "arrow@1x.png",
            "arrow@2x.png",
            "wait-01@1x.png",
            "wait-01@2x.png",
            "wait-02@1x.png",
            "wait-02@2x.png",
        ):
            self.assertTrue((folder / name).is_file(), name)

    def test_mousecape_plist_structure_and_strips(self):
        mousecape_files = [p for p in self.theme_out.iterdir() if p.is_file() and p.name.endswith(".cape")]
        self.assertEqual(len(mousecape_files), 1)
        cape = plistlib.loads(mousecape_files[0].read_bytes())
        self.assertEqual(cape["CapeName"], "测试爪")
        self.assertIn("com.apple.coregraphics.Arrow", cape["Cursors"])
        self.assertIn("com.apple.cursor.4", cape["Cursors"])
        arrow = cape["Cursors"]["com.apple.coregraphics.Arrow"]
        self.assertEqual((arrow["HotSpotX"], arrow["HotSpotY"]), (3.0, 5.0))
        self.assertEqual(arrow["FrameCount"], 1)
        self.assertAlmostEqual(arrow["FrameDuration"], 0.0)
        self.assertEqual(len(arrow["Representations"]), 2)

        wait = cape["Cursors"]["com.apple.cursor.4"]
        self.assertEqual(wait["FrameCount"], 2)
        self.assertAlmostEqual(wait["FrameDuration"], 0.25)
        self.assertEqual(len(wait["Representations"]), 2)
        sizes = []
        for rep in wait["Representations"]:
            with Image.open(io.BytesIO(rep)) as image:
                image = image.convert("RGBA")
                sizes.append((image.width, image.height))
                self.assertEqual(image.getpixel((0, 0)), (255, 0, 0, 255))
                self.assertEqual(image.getpixel((0, image.width)), (0, 0, 255, 255))
        self.assertEqual(sizes, [(32, 64), (64, 128)])

    def test_windows_cur_ani_headers_hotspots_and_inf(self):
        windows = self.theme_out / "windows"
        arrow_blob = (windows / "arrow.cur").read_bytes()
        reserved, kind, count = struct.unpack_from("<HHH", arrow_blob, 0)
        self.assertEqual((reserved, kind, count), (0, 2, 2))
        entries = [
            struct.unpack_from("<BBBBHHII", arrow_blob, 6 + i * 16)
            for i in range(count)
        ]
        self.assertEqual([(e[0], e[1]) for e in entries], [(32, 32), (64, 64)])
        self.assertEqual([(e[4], e[5]) for e in entries], [(3, 5), (6, 10)])

        wait_blob = (windows / "wait.ani").read_bytes()
        self.assertEqual(wait_blob[:4], b"RIFF")
        self.assertEqual(wait_blob[8:12], b"ACON")
        anih_offset = wait_blob.index(b"anih")
        anih_size = struct.unpack_from("<I", wait_blob, anih_offset + 4)[0]
        self.assertEqual(anih_size, 36)
        (*_, frames, steps, _w, _h, bits, planes, _speed, flags) = struct.unpack_from(
            "<IIIIIIIII", wait_blob, anih_offset + 8
        )
        self.assertEqual((frames, steps, bits, planes), (2, 2, 32, 1))
        self.assertTrue(flags & 1)
        rate_offset = wait_blob.index(b"rate")
        rate_size = struct.unpack_from("<I", wait_blob, rate_offset + 4)[0]
        self.assertEqual(struct.unpack_from(f"<{rate_size // 4}I", wait_blob, rate_offset + 8), (15, 15))

        inf_text = (windows / "install.inf").read_text(encoding="utf-16")
        self.assertIn('signature="$CHICAGO$"', inf_text)
        self.assertIn('arrow = "arrow.cur"', inf_text)
        self.assertIn('wait = "wait.ani"', inf_text)
        self.assertIn("arrow.cur", inf_text)
        self.assertIn("wait.ani", inf_text)
        self.assertEqual(inf_text.count("%10%\\%CUR_DIR%"), 17 + 20)

    def test_verify_output_passes_and_checks_size_limit(self):
        result = build_assets.verify_output(self.theme_out)
        self.assertEqual(result["windows_files"], ["arrow.cur", "wait.ani"])
        self.assertLessEqual(result["total_bytes"], build_assets.MAX_TOTAL_BYTES)
        self.assertEqual(
            result["mac_bytes"] + result["mousecape_bytes"] + result["windows_bytes"],
            result["total_bytes"],
        )
        self.assertLessEqual(result["mac_bytes"], build_assets.MAX_PLATFORM_BYTES)
        self.assertLessEqual(result["mousecape_bytes"], build_assets.MAX_PLATFORM_BYTES)
        self.assertLessEqual(result["windows_bytes"], build_assets.MAX_PLATFORM_BYTES)
        with self.assertRaises(build_assets.VerifyError):
            build_assets.verify_output(self.theme_out, max_bytes=1)

    def test_verify_output_passes_and_checks_total_size_limit(self):
        result = build_assets.verify_output(self.theme_out)
        self.assertGreater(result["total_bytes"], 0)
        self.assertLessEqual(result["total_bytes"], build_assets.MAX_TOTAL_BYTES)
        build_assets.verify_output(
            self.theme_out, max_total_bytes=result["total_bytes"]
        )
        with self.assertRaises(build_assets.VerifyError) as ctx:
            build_assets.verify_output(
                self.theme_out, max_total_bytes=result["total_bytes"] - 1
            )
        self.assertIn("总和", str(ctx.exception))

    def test_windows_scheme_reg_has_standard_17_slots_in_order(self):
        manifest = {
            "arrow": {"hotSpot": {"x": 3, "y": 5}, "frameCount": 1, "frameDuration": 0},
            "link": {"hotSpot": {"x": 3, "y": 5}, "frameCount": 1, "frameDuration": 0},
            "wait": {"hotSpot": {"x": 16, "y": 16}, "frameCount": 2, "frameDuration": 0.25},
        }
        specs = {
            "arrow": {"frames": 1, "scales": (1, 2), "colors": [(255, 0, 0, 255)]},
            "link": {"frames": 1, "scales": (1, 2), "colors": [(0, 255, 0, 255)]},
            "wait": {
                "frames": 2,
                "scales": (1, 2),
                "colors": [(255, 0, 0, 255), (0, 0, 255, 255)],
            },
        }
        theme = make_synthetic_theme(self.root / "scheme", manifest, specs)
        theme_out = build_assets.build_theme(theme, self.root / "scheme-out")
        inf_text = (theme_out / "windows" / "install.inf").read_text(encoding="utf-16")

        scheme_line = next(
            line for line in inf_text.splitlines() if "Control Panel\\Cursors\\Schemes" in line
        )
        scheme_value = scheme_line.split(',"')[-1].strip().rstrip('"')
        slots = scheme_value.split(",")
        prefix = "%10%\\%CUR_DIR%\\%"
        self.assertEqual(
            slots,
            [
                f"{prefix}arrow%",
                f"{prefix}arrow%",
                f"{prefix}wait%",
                f"{prefix}wait%",
                f"{prefix}arrow%",
                f"{prefix}arrow%",
                f"{prefix}arrow%",
                f"{prefix}arrow%",
                f"{prefix}arrow%",
                f"{prefix}arrow%",
                f"{prefix}arrow%",
                f"{prefix}arrow%",
                f"{prefix}arrow%",
                f"{prefix}arrow%",
                f"{prefix}link%",
                f"{prefix}arrow%",
                f"{prefix}arrow%",
            ],
        )
        self.assertEqual(len(slots), 17)
        self.assertEqual(slots[14], f"{prefix}link%")
        self.assertEqual(
            build_assets.WINDOWS_SCHEME_ROLES,
            (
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
            ),
        )
        for role in ("Grab", "Pan", "Grabbing"):
            self.assertIn(f'"Control Panel\\Cursors",{role},', inf_text)

    def test_verify_catches_wrong_hotspot_and_bad_ani(self):
        arrow_path = self.theme_out / "windows" / "arrow.cur"
        original = arrow_path.read_bytes()
        corrupted = bytearray(original)
        struct.pack_into("<H", corrupted, 6 + 4, 9)  # first entry hotspot x
        arrow_path.write_bytes(bytes(corrupted))
        with self.assertRaises(build_assets.VerifyError):
            build_assets.verify_output(self.theme_out)
        arrow_path.write_bytes(original)

        wait_path = self.theme_out / "windows" / "wait.ani"
        wait_original = wait_path.read_bytes()
        wait_path.write_bytes(b"RIFX" + wait_original[4:])
        with self.assertRaises(build_assets.VerifyError):
            build_assets.verify_output(self.theme_out)
        wait_path.write_bytes(wait_original)
        build_assets.verify_output(self.theme_out)

    def test_rejects_invalid_manifest(self):
        bad_hotspot = {
            "arrow": {"hotSpot": {"x": 32, "y": 0}, "frameCount": 1, "frameDuration": 0}
        }
        theme = make_synthetic_theme(self.root / "bad1", bad_hotspot, {"arrow": {"frames": 1}})
        with self.assertRaises(build_assets.AssetError):
            build_assets.load_theme(theme)

        bad_state = {
            "bogus": {"hotSpot": {"x": 1, "y": 1}, "frameCount": 1, "frameDuration": 0}
        }
        theme = make_synthetic_theme(self.root / "bad2", bad_state, {"bogus": {"frames": 1}})
        with self.assertRaises(build_assets.AssetError):
            build_assets.load_theme(theme)

        bad_frames = {
            "wait": {"hotSpot": {"x": 1, "y": 1}, "frameCount": 3, "frameDuration": 0.2}
        }
        theme = make_synthetic_theme(
            self.root / "bad3", bad_frames, {"wait": {"frames": 2}}
        )
        with self.assertRaises(build_assets.AssetError):
            build_assets.load_theme(theme)

        too_many = {
            "wait": {"hotSpot": {"x": 1, "y": 1}, "frameCount": 25, "frameDuration": 0.052}
        }
        theme = make_synthetic_theme(
            self.root / "bad3b", too_many, {"wait": {"frames": 25, "scales": (1,)}}
        )
        with self.assertRaises(build_assets.AssetError) as ctx:
            build_assets.load_theme(theme)
        self.assertIn("1～24", str(ctx.exception))

        bad_size = {
            "arrow": {"hotSpot": {"x": 1, "y": 1}, "frameCount": 1, "frameDuration": 0}
        }
        theme = make_synthetic_theme(self.root / "bad4", bad_size, {"arrow": {"frames": 1}})
        write_png(theme / "arrow@2x.png", 160, (1, 2, 3, 4))  # wrong pixel size
        with self.assertRaises(build_assets.AssetError):
            build_assets.load_theme(theme)

    def test_builtin_skins_each_have_distinct_24_frame_wait_in_four_scales(self):
        skins = ["orange", "black", "calico", "tuxedo", "blue-white", "white",
                 "silver-tabby", "siamese"]
        expected_names = sorted(
            f"wait-{frame:02d}@{scale}x.png"
            for scale in build_assets.SCALES
            for frame in range(1, 25)
        )
        signatures = set()
        for skin in skins:
            directory = REPO_ROOT / "art" / skin
            files = sorted(directory.glob("wait-*.png"))
            self.assertEqual([p.name for p in files], expected_names, skin)
            digest = hashlib.sha256()
            for path in files:
                scale = int(path.stem.split("@")[1][:-1])
                with Image.open(path) as image:
                    self.assertEqual(image.size, (32 * scale, 32 * scale), f"{skin}/{path.name}")
                    self.assertEqual(image.mode, "RGBA", f"{skin}/{path.name}")
                    image.load()
                digest.update(path.read_bytes())
            signatures.add(digest.hexdigest())

            manifest = json.loads((directory / "paw.json").read_text(encoding="utf-8"))
            wait = manifest["cursors"]["wait"]
            self.assertEqual(wait["frameCount"], 24, skin)
            self.assertAlmostEqual(wait["frameDuration"], 0.052, places=9, msg=skin)
            self.assertEqual(wait["hotSpot"], {"x": 16, "y": 16}, skin)
            loaded = build_assets.load_theme(directory)
            wait_spec = next(spec for spec in loaded.cursors if spec.state == "wait")
            self.assertEqual(wait_spec.frame_count, 24, skin)
        self.assertEqual(len(signatures), len(skins))

    def test_wait_chain_has_126_complete_frames(self):
        chain = REPO_ROOT / "art" / "wait-chain"
        meta = json.loads((chain / "meta.json").read_text(encoding="utf-8"))
        self.assertEqual(
            meta, {"frameCount": 126, "frameDuration": 0.03125, "hotSpot": [16, 16]}
        )
        files = sorted(chain.glob("wait-*@2x.png"))
        self.assertEqual(
            [p.name for p in files],
            sorted(f"wait-{frame:02d}@2x.png" for frame in range(1, 127)),
        )
        for path in files:
            with Image.open(path) as image:
                self.assertEqual(image.size, (64, 64), path.name)
                self.assertEqual(image.mode, "RGBA", path.name)
                image.verify()

    def test_real_orange_theme_has_24_frame_wait_and_compact_output(self):
        theme_out = build_assets.build_theme(REPO_ROOT / "art" / "orange", self.root / "orange")
        result = build_assets.verify_output(theme_out)
        manifest = json.loads((REPO_ROOT / "art" / "orange" / "paw.json").read_text(encoding="utf-8"))
        self.assertEqual(manifest["cursors"]["wait"]["frameCount"], 24)
        self.assertAlmostEqual(manifest["cursors"]["wait"]["frameDuration"], 0.052)
        self.assertIn("wait.ani", result["windows_files"])
        self.assertLess(result["mac_bytes"], 3 * 1024 * 1024)
        self.assertLess(result["windows_bytes"], 3 * 1024 * 1024)
        self.assertLess(result["total_bytes"], 8 * 1024 * 1024)

    def test_placeholder_theme_under_one_megabyte(self):
        source = REPO_ROOT / "art" / "placeholder"
        out_root = self.root / "real"
        theme_out = build_assets.build_theme(source, out_root)
        result = build_assets.verify_output(theme_out)
        self.assertLessEqual(result["total_bytes"], build_assets.MAX_TOTAL_BYTES)
        self.assertLessEqual(result["mac_bytes"], build_assets.MAX_PLATFORM_BYTES)
        self.assertLessEqual(result["mousecape_bytes"], build_assets.MAX_PLATFORM_BYTES)
        self.assertLessEqual(result["windows_bytes"], build_assets.MAX_PLATFORM_BYTES)
        self.assertEqual(sorted(result["windows_files"]), ["arrow.cur", "link.cur"])

    def test_all_22_states_with_24_frame_wait_and_windows_help_mapping(self):
        self.assertEqual(set(build_assets.CURSOR_STATES), set(build_assets.MAC_CAPE_IDS))
        self.assertEqual(len(build_assets.CURSOR_STATES), 22)
        manifest = {}
        specs = {}
        for index, state in enumerate(build_assets.CURSOR_STATES):
            if state == "wait":
                manifest[state] = {
                    "hotSpot": {"x": 16, "y": 16},
                    "frameCount": 24,
                    "frameDuration": 0.052,
                }
                specs[state] = {
                    "frames": 24,
                    "scales": (1, 2),
                    "colors": [(255, 0, 0, 255), (0, 0, 255, 255)],
                }
            else:
                manifest[state] = {
                    "hotSpot": {"x": 8 + index % 8, "y": 8 + index % 8},
                    "frameCount": 1,
                    "frameDuration": 0,
                }
                specs[state] = {
                    "frames": 1,
                    "scales": (1, 2),
                    "colors": [(index * 10 % 255, 20, 30, 255)],
                }
        theme = make_synthetic_theme(self.root / "all22", manifest, specs)
        theme_out = build_assets.build_theme(theme, self.root / "all22-out")
        result = build_assets.verify_output(theme_out)
        self.assertEqual(len(result["windows_files"]), 22)
        self.assertIn("wait.ani", result["windows_files"])
        self.assertIn("help.cur", result["windows_files"])
        self.assertLessEqual(result["mac_bytes"], build_assets.MAX_PLATFORM_BYTES)
        self.assertLessEqual(result["mousecape_bytes"], build_assets.MAX_PLATFORM_BYTES)
        self.assertLessEqual(result["windows_bytes"], build_assets.MAX_PLATFORM_BYTES)

        mousecape_files = [
            p for p in theme_out.iterdir() if p.is_file() and p.name.endswith(".cape")
        ]
        cape = plistlib.loads(mousecape_files[0].read_bytes())
        self.assertNotIn("com.apple.coregraphics.Empty", cape["Cursors"])
        for state in build_assets.CURSOR_STATES:
            for identifier in build_assets.MAC_CAPE_IDS[state]:
                self.assertIn(identifier, cape["Cursors"], f"{state}: {identifier}")

        inf_text = (theme_out / "windows" / "install.inf").read_text(encoding="utf-16")
        scheme_line = next(
            line for line in inf_text.splitlines() if "Control Panel\\Cursors\\Schemes" in line
        )
        scheme_value = scheme_line.split(',"')[-1].strip().rstrip('"')
        slots = scheme_value.split(",")
        prefix = "%10%\\%CUR_DIR%\\%"
        self.assertEqual(
            slots,
            [
                f"{prefix}arrow%",
                f"{prefix}help%",
                f"{prefix}wait%",
                f"{prefix}wait%",
                f"{prefix}crosshair%",
                f"{prefix}text%",
                f"{prefix}text%",
                f"{prefix}not-allowed%",
                f"{prefix}resize-ns%",
                f"{prefix}resize-ew%",
                f"{prefix}resize-nwse%",
                f"{prefix}resize-nesw%",
                f"{prefix}grab-open%",
                f"{prefix}arrow%",
                f"{prefix}link%",
                f"{prefix}arrow%",
                f"{prefix}arrow%",
            ],
        )
        self.assertEqual(slots[1], f"{prefix}help%")
        self.assertIn('help = "help.cur"', inf_text)

    def test_help_slot_falls_back_to_arrow_when_help_missing(self):
        manifest = {
            "arrow": {"hotSpot": {"x": 3, "y": 5}, "frameCount": 1, "frameDuration": 0},
        }
        specs = {"arrow": {"frames": 1, "scales": (1, 2), "colors": [(1, 2, 3, 255)]}}
        theme = make_synthetic_theme(self.root / "nohelp", manifest, specs)
        theme_out = build_assets.build_theme(theme, self.root / "nohelp-out")
        inf_text = (theme_out / "windows" / "install.inf").read_text(encoding="utf-16")
        scheme_line = next(
            line for line in inf_text.splitlines() if "Control Panel\\Cursors\\Schemes" in line
        )
        slots = scheme_line.split(',"')[-1].strip().rstrip('"').split(",")
        self.assertEqual(slots[1], "%10%\\%CUR_DIR%\\%arrow%")


if __name__ == "__main__":
    unittest.main()
