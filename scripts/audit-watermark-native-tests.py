"""Pure comparator and rejected-first-case ledger fixtures; no native/Cargo/Git."""

from pathlib import Path
import runpy
import unittest

from PIL import Image

HERE = Path(__file__).resolve().parent
AUDIT = runpy.run_path(str(HERE / "audit-watermark-native.py"))
ROOT = next(base for base in (HERE, HERE / "candidate", HERE.parent, Path.cwd())
            if (base / "evidence/parity/watermark/native-windows/original-proposal/check-watermark-windows.py").is_file())
RAW = (ROOT / "evidence/parity/watermark/native-windows/original-proposal/check-watermark-windows.py").read_bytes()
PURE = AUDIT["pure_comparators"](RAW)


class LedgerTests(unittest.TestCase):
    def test_same_pixels(self):
        value = Image.new("RGBA", (2, 2), (0, 0, 0, 0))
        self.assertTrue(PURE["difference"](value, value)["exact"])

    def test_transparent_rgb_byte_is_not_ignored(self):
        first = Image.new("RGBA", (2, 2), (0, 0, 0, 0))
        second = first.copy()
        second.putpixel((1, 1), (1, 0, 0, 0))
        result = PURE["difference"](first, second)
        self.assertFalse(result["exact"])
        self.assertEqual(result["difference_bounds"], [1, 1, 2, 2])

    def test_alpha_difference_is_not_ignored(self):
        first = Image.new("RGBA", (2, 2), (0, 0, 0, 0))
        second = first.copy()
        second.putpixel((0, 0), (0, 0, 0, 1))
        self.assertEqual(PURE["difference"](first, second)["different_per_channel"], [0, 0, 0, 1])

    def test_last_atlas_byte_is_checked(self):
        cell = bytes(range(16))
        raw = (cell[:8] * 3 + cell[8:] * 3) * 2
        self.assertTrue(PURE["periodic_cell"](raw, (6, 4), (2, 2))[1]["all_atlas_bytes_periodic"])
        self.assertFalse(PURE["periodic_cell"](raw[:-1] + bytes([raw[-1] ^ 1]), (6, 4), (2, 2))[1]["all_atlas_bytes_periodic"])

    def test_extent_mismatch_rejected(self):
        with self.assertRaises(ValueError):
            PURE["difference"](Image.new("RGB", (2, 2)), Image.new("RGB", (3, 2)))

    def test_invalid_first_case_does_not_remove_later_eleven(self):
        cases = [{"capture_valid": False, "full_frame_exact": False, "tile_browser_rgba_exact": False}]
        cases += [{"capture_valid": True, "full_frame_exact": True, "tile_browser_rgba_exact": True} for _ in range(11)]
        result = AUDIT["aggregate"](cases)
        self.assertEqual((result["case_count"], result["valid_capture_count"]), (12, 11))
        self.assertFalse(result["passed"])

    def test_valid_capture_is_insufficient_for_pixel_pass(self):
        result = AUDIT["aggregate"]([{"capture_valid": True, "full_frame_exact": False, "tile_browser_rgba_exact": False} for _ in range(12)])
        self.assertTrue(result["native_cases_valid"])
        self.assertFalse(result["passed"])

    def test_one_failed_tile_rejects_whole_strict_gate(self):
        cases = [{"capture_valid": True, "full_frame_exact": True, "tile_browser_rgba_exact": True} for _ in range(12)]
        cases[-1]["tile_browser_rgba_exact"] = False
        self.assertFalse(AUDIT["aggregate"](cases)["passed"])

    def test_only_exact_all_cases_pass_strict_gate(self):
        self.assertTrue(AUDIT["aggregate"]([{"capture_valid": True, "full_frame_exact": True, "tile_browser_rgba_exact": True} for _ in range(12)])["passed"])


if __name__ == "__main__":
    unittest.main()
