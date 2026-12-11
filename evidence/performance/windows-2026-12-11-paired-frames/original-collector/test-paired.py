"""Pure fixtures and mocked processes/Win32 only: never open a native window or execute an EXE."""
from contextlib import redirect_stderr
import ctypes as ct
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

    def collect_mocked(self, root, owner=246, dpi=144, size=None, missing_csv=False):
        class Process:
            pid = 246

            def __init__(self):
                self.polls = 0

            def __enter__(self):
                return self

            def __exit__(self, *args):
                pass

            def poll(self):
                self.polls += 1
                return None if self.polls <= 101 else 1

            def wait(self, timeout):
                return 1

            def kill(self):
                self.polls = 102

        def popen(args, **kwargs):
            self.assertEqual(args[0], str(root / "frozen.exe"))
            self.assertEqual(kwargs["env"]["APEX_BENCHMARK_FRAMES_CSV"], str((root / "run/frames.csv").resolve()))
            kwargs["stderr"].write(LOG.encode())
            if not missing_csv:
                Path(kwargs["env"]["APEX_BENCHMARK_FRAMES_CSV"]).write_text(CSV, encoding="utf-8", newline="\n")
            return Process()

        def window_pid(window, pointer):
            pointer._obj.value = owner
            return 1

        with patch.object(collector.sp, "Popen", side_effect=popen), patch.object(measure.time, "sleep"), \
                patch.object(measure.Desktop, "window", return_value=117), \
                patch.object(measure.Desktop, "ensure_exposed", return_value=False), \
                patch.object(measure.Desktop, "screen_points", return_value=([1] * 8, size or [1620, 1110])), \
                patch.object(measure.Desktop, "window_pid", side_effect=window_pid), \
                patch.object(measure.Desktop, "dpi", return_value=dpi), \
                patch.object(measure.Desktop, "window_at", return_value=117), redirect_stderr(io.StringIO()):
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

    def test_missing_export_does_not_pass_collection(self):
        with tempfile.TemporaryDirectory(dir=HERE, prefix="self-test-") as temporary:
            result = self.collect_mocked(Path(temporary), missing_csv=True)
            self.assertFalse(result["collection_complete"])
            self.assertIn("collection_error", result)


if __name__ == "__main__":
    unittest.main()
