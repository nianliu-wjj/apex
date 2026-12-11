"""Check Windows input collector rejection and observation boundaries without opening windows."""
import importlib.util
from itertools import count
from pathlib import Path
import unittest
from unittest.mock import patch
from types import SimpleNamespace

spec = importlib.util.spec_from_file_location("measure_winc", Path(__file__).with_name("measure-winc-windows.py"))
measure = importlib.util.module_from_spec(spec)
spec.loader.exec_module(measure)


class InputObservations(unittest.TestCase):
    def test_expected_theme_ignores_other_changed_colors(self):
        with patch.object(measure.Desktop, "key") as key, \
                patch.object(measure.Desktop, "canvas_color", side_effect=[0x111111, 0x222222, 0x333333]), \
                patch.object(measure.time, "perf_counter_ns", side_effect=count(0, 1_000_000)), \
                patch.object(measure.time, "sleep"):
            row = measure.theme_change(123, 0x111111, 0x333333)
        key.assert_called_once_with(123, 0x20)
        self.assertEqual(row, {"first_match_ms": 9, "sample_ms": 1,
                               "last_sample_without_match_ms": 6, "color_bgr": 0x333333})

    def test_occluded_sample_is_an_error(self):
        with patch.object(measure.Desktop, "key"), \
                patch.object(measure.Desktop, "canvas_color", side_effect=RuntimeError("occluded")):
            with self.assertRaisesRegex(RuntimeError, "occluded"):
                measure.theme_change(123, 0x111111, 0x333333)

    def test_timeout_is_not_a_latency_sample(self):
        with patch.object(measure.Desktop, "key"), \
                patch.object(measure.Desktop, "canvas_color") as pixels, \
                patch.object(measure.time, "perf_counter_ns", side_effect=[0, 5_000_000_000]):
            with self.assertRaisesRegex(RuntimeError, "within 5 seconds"):
                measure.theme_change(123, 0x111111, 0x333333)
        pixels.assert_not_called()

    def test_key_pair_and_missing_scan_code(self):
        with patch.object(measure.Desktop, "scan_code", return_value=57), \
                patch.object(measure.Desktop, "post", return_value=True) as post:
            measure.Desktop.key(123, 0x20)
        self.assertEqual([call.args for call in post.call_args_list],
                         [(123, 0x0100, 0x20, 1 | 57 << 16), (123, 0x0101, 0x20, 0xC0000001 | 57 << 16)])
        with patch.object(measure.Desktop, "scan_code", return_value=0), \
                patch.object(measure.Desktop, "post") as post:
            with self.assertRaisesRegex(RuntimeError, "no scan code"):
                measure.Desktop.key(123, 0x20)
        post.assert_not_called()


class CadenceObservations(unittest.TestCase):
    def test_initial_show_losing_topmost_is_repaired_without_resetting_existing_topmost(self):
        with patch.object(measure.Desktop, "window_style", side_effect=[0, 0x8, 0, 0x8]), \
                patch.object(measure.Desktop, "expose") as expose:
            self.assertEqual([measure.Desktop.ensure_exposed(123) for _ in range(4)],
                             [True, False, True, False])
        self.assertEqual([call.args for call in expose.call_args_list], [(123,), (123,)])

    def test_environment_does_not_query_wmi(self):
        version = SimpleNamespace(major=10, minor=0, build=12345, service_pack="")
        with patch.object(measure.sys, "getwindowsversion", return_value=version), \
                patch.dict(measure.os.environ, {"PROCESSOR_ARCHITEW6432": "ARM64",
                                               "PROCESSOR_ARCHITECTURE": "AMD64",
                                               "PROCESSOR_IDENTIFIER": "test CPU"}), \
                patch.object(measure.platform, "win32_ver", side_effect=AssertionError("WMI")), \
                patch.object(measure.platform, "machine", side_effect=AssertionError("WMI")), \
                patch.object(measure.platform, "processor", side_effect=AssertionError("WMI")):
            row = measure.windows_environment()
        self.assertEqual(row["windows"]["build"], 12345)
        self.assertEqual((row["architecture"], row["processor"]), ("ARM64", "test CPU"))

    def test_two_late_intervals_fail_even_when_percentile_and_fps_pass(self):
        for hz in (120, 144, 165, 180):
            row = {"effective_hz": hz, "fps": hz, "cadence_p95_ms": 999 / hz,
                   "max_consecutive_late_intervals": 1}
            self.assertTrue(measure.cadence_budget_met(row, hz))
            for count in (2, 100, -1, 0.5, float("nan"), float("inf")):
                self.assertFalse(measure.cadence_budget_met({**row, "max_consecutive_late_intervals": count}, hz))

    def test_legacy_sample_cannot_silently_pass_without_streak_observation(self):
        with self.assertRaises(KeyError):
            measure.cadence_budget_met({"effective_hz": 165, "fps": 165, "cadence_p95_ms": 6}, 165)


if __name__ == "__main__":
    unittest.main()
