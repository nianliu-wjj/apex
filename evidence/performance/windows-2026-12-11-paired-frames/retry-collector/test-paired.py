"""Pure fixtures and mocked processes/Win32 only: never open a native window or execute an EXE."""
from contextlib import redirect_stderr
import ctypes as ct
from ctypes import wintypes as w
import io
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
from paired_identity import (ROOT, current_source, digest, frozen_identity, load_analyzer,
                             load_measure, load_module, snapshot)

HERE = Path(__file__).resolve().parent
collector = load_module("paired_collector_under_test", HERE / "collect-paired.py")
analyzer = load_analyzer()


class ForbiddenFunction:
    def __call__(self, *args):
        raise AssertionError("a self-test invoked a native DLL function")


class ForbiddenDll:
    def __getattr__(self, name):
        return ForbiddenFunction()


with patch.object(ct, "WinDLL", return_value=ForbiddenDll()):
    measure = load_measure()


def put(path, value):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(value, indent=2) + "\n", encoding="utf-8", newline="\n")


def fixture(root):
    frozen, checks = root / "frozen", root / "checks"
    frozen.mkdir()
    checks.mkdir()
    source = root / "src.rs"
    source.write_bytes(b"fixture source\n")
    expected = {"src.rs": digest(source)}
    for directory in (frozen, checks):
        put(directory / "source-before.json", expected)
        put(directory / "source-after.json", expected)
    exe = frozen / "apex-workbench.exe"
    exe.write_bytes(b"not an executable: identity fixture only")
    (frozen / "build.txt").write_bytes(b"fixture build transcript\n")
    build = {"command": ["cargo", "build", "--release", "-p", "apex-workbench"],
             "exit_code": 0, "source_unchanged": True, "source_count": 1,
             "build_sha256": digest(frozen / "build.txt"),
             "binary": {"path": "frozen/apex-workbench.exe", "bytes": exe.stat().st_size, "sha256": digest(exe)}}
    put(frozen / "build-identity.json", build)
    records = []
    for name in ("workbench-tests", "workbench-clippy", "owned-format", "analyzer-self-test"):
        raw = checks / f"{name}.txt"
        raw.write_bytes(f"fixture {name}\n".encode())
        records.append({"name": name, "exit_code": 0, "source_unchanged": True, "raw_sha256": digest(raw)})
    put(checks / "checks.json", records)
    return frozen, checks, expected


CSV = """# schema=apex.benchmark.frames.v1
# coverage=whole60
# complete=true
# effective_hz=120
# discarded_frames=0
# elapsed_ns=60000000000
# seconds=60
# retained_frames=4
# observed_frames=4
# scenario=Table
# backend=Gpu
sequence,window_sequence,elapsed_ns,interval_ns,render_ns,prepare_ns,present_ns,sync_ns
1,242,0,,1000000,200000,100000,300000
2,243,8000000,8000000,1000000,200000,100000,300000
3,244,17000000,9000000,1000000,200000,100000,300000
4,245,60000000000,59983000000,1000000,200000,100000,300000
"""
LOG = """Workbench desktop window ready width=1620 height=1110 scale=1.5 monitor_hz=Some(180) effective_hz=120 vsync=true
Completed 60s native benchmark scenario=Table backend=Gpu debug=false effective_hz=120 seconds=60 fps=0.0666666666667 gpu_frames=4 scrolled_frames=4 cadence_p95_ms=8 render_p95_ms=1 prepare_p95_ms=0.2 present_p95_ms=0.1 max_consecutive_late_intervals=2 passed=false
Native release benchmark exceeded a performance budget
"""


class IdentityTests(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory(dir=HERE, prefix="self-test-")
        self.root = Path(self.temporary.name)
        self.frozen, self.checks, self.expected = fixture(self.root)

    def tearDown(self):
        self.temporary.cleanup()

    def test_actual_build_schema_without_fake_release_check_or_hardcoded_count(self):
        identity, expected = frozen_identity(self.frozen, self.checks, self.root)
        self.assertEqual(identity["source_count"], 1)
        self.assertEqual(current_source(expected, self.root), self.expected)

    def test_binary_and_build_raw_tampering_rejected(self):
        for name, message in (("apex-workbench.exe", "executable"), ("build.txt", "raw log")):
            path = self.frozen / name
            original = path.read_bytes()
            path.write_bytes(original + b"tampered")
            with self.assertRaisesRegex(ValueError, message):
                frozen_identity(self.frozen, self.checks, self.root)
            path.write_bytes(original)

    def test_regression_raw_and_missing_checks_rejected(self):
        raw = self.checks / "workbench-tests.txt"
        original = raw.read_bytes()
        raw.write_bytes(original + b"x")
        with self.assertRaisesRegex(ValueError, "raw check changed"):
            frozen_identity(self.frozen, self.checks, self.root)
        raw.write_bytes(original)
        records = json.loads((self.checks / "checks.json").read_bytes())
        put(self.checks / "checks.json", records[:-1])
        with self.assertRaisesRegex(ValueError, "missing or duplicate"):
            frozen_identity(self.frozen, self.checks, self.root)

    def test_failed_or_source_changed_checks_rejected(self):
        records = json.loads((self.checks / "checks.json").read_bytes())
        for change in ({"exit_code": 1}, {"source_unchanged": False}):
            put(self.checks / "checks.json", [{**records[0], **change}, *records[1:]])
            with self.assertRaisesRegex(ValueError, "failed check"):
                frozen_identity(self.frozen, self.checks, self.root)

    def test_snapshot_raw_mismatch_and_cross_stage_source_mismatch_rejected(self):
        (self.frozen / "source-after.json").write_bytes(b"{}")
        with self.assertRaisesRegex(ValueError, "snapshots differ"):
            frozen_identity(self.frozen, self.checks, self.root)
        put(self.frozen / "source-after.json", self.expected)
        for name in ("source-before.json", "source-after.json"):
            put(self.checks / name, {"src.rs": "0" * 64})
        with self.assertRaisesRegex(ValueError, "regression and release"):
            frozen_identity(self.frozen, self.checks, self.root)

    def test_source_mutation_and_unsafe_manifest_rejected(self):
        (self.root / "src.rs").write_bytes(b"changed")
        with self.assertRaisesRegex(ValueError, "current source differs"):
            current_source(self.expected, self.root)
        for name in ("source-before.json", "source-after.json"):
            put(self.frozen / name, {"../outside.rs": "0" * 64})
        with self.assertRaisesRegex(ValueError, "unsafe source"):
            snapshot(self.frozen)


class CollectorTests(unittest.TestCase):
    def test_case_insensitive_inherited_export_path_is_replaced(self):
        path = HERE / "new.csv"
        env = collector.launch_environment({"apex_benchmark_frames_csv": "old.csv", "Apex_Log": "trace", "Keep": "yes"}, path)
        self.assertEqual(env, {"Keep": "yes", "APEX_BENCHMARK_FRAMES_CSV": str(path.resolve())})

    def test_cli_requires_exactly_one_explicit_vsync_mode(self):
        base = ["--frozen-dir", "f", "--regression-dir", "r", "--output", "o"]
        self.assertTrue(collector.parser().parse_args([*base, "--vsync"]).vsync)
        self.assertTrue(collector.parser().parse_args([*base, "--no-vsync"]).no_vsync)
        for extra in ([], ["--vsync", "--no-vsync"], ["--vsync", "--target-hz", "60"]):
            with redirect_stderr(io.StringIO()), self.assertRaises(SystemExit):
                collector.parser().parse_args([*base, *extra])

    def test_ready_metadata_backend_extent_dpi_vsync_and_refresh_changes_rejected(self):
        self.assertEqual(collector.completed_fields(LOG, "gpu", 120, True)["gpu_frames"], "4")
        for invalid in (LOG.replace("backend=Gpu", "backend=Software"), LOG.replace("width=1620", "width=1600"),
                        LOG.replace("scale=1.5", "scale=1"), LOG.replace("vsync=true", "vsync=false"),
                        LOG + "Workbench display refresh rate changed\n", LOG + LOG):
            with self.assertRaises(ValueError):
                collector.completed_fields(invalid, "gpu", 120, True)

    def test_handwritten_whole60_two_late_intervals_remain_failed(self):
        metadata, frames = analyzer.parse(CSV)
        result = analyzer.analyze(metadata, frames)
        self.assertEqual(result["maximum_consecutive_late_intervals"], 2)
        self.assertFalse(result["unchanged_budget_checks_recomputable_from_export"]["no_two_consecutive_over_budget"])
        self.assertIsNone(result["overall_acceptance"])
        self.assertIsNone(result["causal_conclusion"])

    def test_missing_truncated_or_fabricated_csv_rejected(self):
        for invalid in (CSV.replace("# complete=true", "# complete=false"), CSV.replace("# discarded_frames=0", "# discarded_frames=1"),
                        CSV.replace("1,242,0,,", "1,242,0,0,"), CSV.replace("4,245,", "4,246,"),
                        CSV.replace("# observed_frames=4", "# observed_frames=5")):
            with self.assertRaises(ValueError):
                analyzer.parse(invalid)

    def test_whole60_streak_disagreement_is_a_fidelity_error(self):
        with tempfile.TemporaryDirectory(dir=HERE, prefix="self-test-") as temporary:
            csv_path = Path(temporary) / "frames.csv"
            csv_path.write_text(CSV, encoding="utf-8", newline="\n")
            with self.assertRaisesRegex(ValueError, "fidelity error"):
                collector.paired_analysis(analyzer, csv_path,
                    LOG.replace("max_consecutive_late_intervals=2", "max_consecutive_late_intervals=1"),
                    {}, "gpu", 120, True)

    def collect_mocked(self, root, owner=246, dpi=144, size=None, missing_csv=False,
                       visible=True, exists=True, screen_error=None, occluded=False,
                       diagnostic_error_at=0, wait_timeout=False):
        instances, at_calls = [], [0]
        class Process:
            pid = 246

            def __init__(self):
                self.ticks, self.finished, self.killed = 0, False, False

            def __enter__(self):
                return self

            def __exit__(self, *args):
                pass

            def poll(self):
                return 1 if self.finished or self.ticks >= 100 else None

            def wait(self, timeout):
                if wait_timeout and not self.killed:
                    raise collector.sp.TimeoutExpired("mocked executable", timeout)
                self.finished = True
                return 1

            def kill(self):
                self.killed, self.finished = True, True

        def popen(args, **kwargs):
            self.assertEqual(args[0], str(root / "frozen.exe"))
            self.assertEqual(kwargs["env"]["APEX_BENCHMARK_FRAMES_CSV"], str((root / "run/frames.csv").resolve()))
            kwargs["stderr"].write(LOG.encode())
            if not missing_csv:
                Path(kwargs["env"]["APEX_BENCHMARK_FRAMES_CSV"]).write_text(CSV, encoding="utf-8", newline="\n")
            proc = Process()
            instances.append(proc)
            return proc

        def window_pid(window, pointer):
            pointer._obj.value = owner if window == 117 else 777
            return 1

        def sleep(seconds):
            if seconds == 0.5:
                instances[0].ticks += 1

        def window_at(point):
            at_calls[0] += 1
            if at_calls[0] == diagnostic_error_at:
                raise OSError("native WindowFromPoint diagnostic failure")
            return 500 if occluded and point.x == 3 else 117

        with patch.object(collector.sp, "Popen", side_effect=popen), patch.object(measure.time, "sleep", side_effect=sleep), \
                patch.object(measure.Desktop, "window", return_value=117), \
                patch.object(measure.Desktop, "ensure_exposed", return_value=False), \
                patch.object(measure.Desktop, "screen_points", return_value=([w.POINT(i, i * 2) for i in range(8)], size if size is not None else [1620, 1110]), side_effect=screen_error), \
                patch.object(measure.Desktop, "window_pid", side_effect=window_pid), \
                patch.object(measure.Desktop, "dpi", return_value=dpi), \
                patch.object(measure.Desktop, "visible", side_effect=lambda window: visible if window == 117 else True), \
                patch.object(measure, "api", return_value=lambda window: exists if window == 117 else True), \
                patch.object(measure.Desktop, "window_at", side_effect=window_at), redirect_stderr(io.StringIO()):
            return collector.collect_one(measure, analyzer, root / "frozen.exe", root / "run", "gpu", 120, True)

    def test_real_legacy_parser_with_mocked_process_retains_budget_failure_as_complete_diagnostic(self):
        with tempfile.TemporaryDirectory(dir=HERE, prefix="self-test-") as temporary:
            root = Path(temporary)
            result = self.collect_mocked(root)
            self.assertTrue(result["collection_complete"])
            self.assertFalse(result["workbench_internal_pass"])
            self.assertFalse(result["legacy_cadence_subset_passed"])
            self.assertFalse(result["csv_budget_subset"]["no_two_consecutive_over_budget"])
            self.assertEqual(result["legacy_cadence_sample"]["exit_code"], 1)
            self.assertEqual(len(json.loads((root / "run/window-observations.json").read_bytes())), 100)
            self.assertIsNone(result["overall_acceptance"])

    def test_foreign_pid_wrong_actual_client_or_dpi_rejected_and_raw_retained(self):
        for parameters in ({"owner": 999}, {"dpi": 96}, {"size": [1600, 1100]}):
            with tempfile.TemporaryDirectory(dir=HERE, prefix="self-test-") as temporary:
                root = Path(temporary)
                result = self.collect_mocked(root, **parameters)
                self.assertFalse(result["collection_complete"])
                self.assertIn("rejected", result["legacy_cadence_sample"])
                self.assertTrue((root / "run/gpu-1.log").is_file())
                sample = json.loads((root / "run/window-samples.json").read_bytes())[0]
                self.assertEqual(sample["client_px"], parameters.get("size", [1620, 1110]))
                self.assertEqual(sample["native_state"]["owner_pid"], parameters.get("owner", 246))
                self.assertEqual(sample["native_state"]["dpi"], parameters.get("dpi", 144))
                self.assertTrue(sample["native_state"]["visible"])
                self.assertTrue(sample["native_state"]["is_window"])
                self.assertIsNone(sample["native_state"]["process_poll"])

    def test_missing_export_does_not_pass_collection(self):
        with tempfile.TemporaryDirectory(dir=HERE, prefix="self-test-") as temporary:
            result = self.collect_mocked(Path(temporary), missing_csv=True)
            self.assertFalse(result["collection_complete"])
            self.assertIn("collection_error", result)

    def test_all_eight_diagnostic_points_and_actual_legacy_short_circuit_are_preserved(self):
        with tempfile.TemporaryDirectory(dir=HERE, prefix="self-test-") as temporary:
            root = Path(temporary)
            result = self.collect_mocked(root, occluded=True)
            self.assertFalse(result["collection_complete"])
            self.assertEqual(result["legacy_cadence_sample"]["occluded_checks"], 100)
            sample = json.loads((root / "run/window-samples.json").read_bytes())[0]
            self.assertEqual(len(sample["diagnostic_points"]), 8)
            self.assertEqual(len(sample["legacy_points"]), 4)
            found = sample["legacy_points"][-1]["found"]
            self.assertEqual((found["hwnd"], found["owner_pid"], found["visible"]), (500, 777, True))
            self.assertEqual(sample["legacy_points"][-1]["screen_px"], [3, 6])

    def test_zero_client_invisible_or_vanished_window_uses_old_closed_path_with_raw_state(self):
        for parameters in ({"size": [0, 0]}, {"visible": False}, {"exists": False}):
            with tempfile.TemporaryDirectory(dir=HERE, prefix="self-test-") as temporary:
                root = Path(temporary)
                result = self.collect_mocked(root, **parameters)
                self.assertFalse(result["collection_complete"])
                self.assertEqual(result["legacy_cadence_sample"]["expose_checks"], 0)
                self.assertEqual(result["legacy_cadence_sample"]["rejected"], "client resized or did not match calibration")
                sample = json.loads((root / "run/window-samples.json").read_bytes())[0]
                self.assertEqual(sample["status"], "closing_or_not_drawable")
                self.assertEqual(sample["client_px"], parameters.get("size", [1620, 1110]))
                self.assertEqual(sample["native_state"]["visible"], parameters.get("visible", True))
                self.assertEqual(sample["native_state"]["is_window"], parameters.get("exists", True))

    def test_original_screen_points_exception_preserves_raw_error_and_native_state(self):
        with tempfile.TemporaryDirectory(dir=HERE, prefix="self-test-") as temporary:
            root = Path(temporary)
            result = self.collect_mocked(root, screen_error=OSError("native GetClientRect failure"), exists=False)
            self.assertFalse(result["collection_complete"])
            sample = json.loads((root / "run/window-samples.json").read_bytes())[0]
            self.assertEqual(sample["screen_points_error"], "native GetClientRect failure")
            self.assertNotIn("client_px", sample)
            self.assertFalse(sample["native_state"]["is_window"])

    def test_partial_diagnostic_queries_do_not_fabricate_points_or_replace_legacy_gate(self):
        with tempfile.TemporaryDirectory(dir=HERE, prefix="self-test-") as temporary:
            root = Path(temporary)
            result = self.collect_mocked(root, diagnostic_error_at=3)
            self.assertTrue(result["collection_complete"])
            sample = json.loads((root / "run/window-samples.json").read_bytes())[0]
            self.assertEqual(len(sample["diagnostic_points"]), 2)
            self.assertEqual(len(sample["legacy_points"]), 8)
            self.assertEqual(sample["diagnostic_point_failure"]["screen_px"], [2, 4])
            self.assertNotIn("found", sample["diagnostic_point_failure"])

    def test_cleanup_records_alive_poll_and_collector_kill_without_budget_inference(self):
        with tempfile.TemporaryDirectory(dir=HERE, prefix="self-test-") as temporary:
            root = Path(temporary)
            result = self.collect_mocked(root, visible=False, wait_timeout=True)
            self.assertFalse(result["collection_complete"])
            process = json.loads((root / "run/process.json").read_bytes())
            self.assertIsNone(process["cleanup_before_poll"])
            self.assertTrue(process["collector_killed"])
            self.assertEqual(process["exit_code"], 1)

    def test_legacy_window_from_point_exception_keeps_actual_failed_attempt(self):
        with tempfile.TemporaryDirectory(dir=HERE, prefix="self-test-") as temporary:
            root = Path(temporary)
            result = self.collect_mocked(root, diagnostic_error_at=9)
            self.assertFalse(result["collection_complete"])
            sample = json.loads((root / "run/window-samples.json").read_bytes())[0]
            self.assertEqual(len(sample["diagnostic_points"]), 8)
            self.assertEqual(len(sample["legacy_points"]), 1)
            failed = sample["legacy_points"][0]
            self.assertEqual(failed["screen_px"], [0, 0])
            self.assertEqual(failed["query_error"], "native WindowFromPoint diagnostic failure")
            self.assertNotIn("found", failed)
            self.assertEqual(failed["owned_state_at_error"]["owner_pid"], 246)


if __name__ == "__main__":
    unittest.main()
