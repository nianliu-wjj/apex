"""Offline raw-log/patch/Git storage fixtures; no Cargo or native execution."""
import importlib.util
from pathlib import Path
import unittest
from unittest.mock import patch

spec = importlib.util.spec_from_file_location("window_ids_audit", Path(__file__).with_name("audit-window-ids.py"))
audit = importlib.util.module_from_spec(spec)
spec.loader.exec_module(audit)


class Fixtures(unittest.TestCase):
    def test_raw_result_totals_include_ignored_and_filtered(self):
        raw = (b"     Running a\r\n"
               b"test result: ok. 12 passed; 0 failed; 1 ignored; 0 measured; 16 filtered out; finished in 0s\r\n"
               b"     Running b\r\n"
               b"test result: ok. 0 passed; 0 failed; 2 ignored; 0 measured; 0 filtered out; finished in 0s\r\n")
        result = audit.tests_from_raw(raw)
        self.assertEqual((result["test_result_count"], result["running_program_headers"], result["passed"], result["ignored"], result["filtered"]), (2, 2, 12, 3, 16))

    def test_failed_and_incomplete_raw_do_not_become_pass(self):
        result = audit.tests_from_raw(b"test result: FAILED. 2 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out;\n")
        self.assertEqual(result["failed"], 1)
        self.assertEqual(result["results"][0]["status"], "FAILED")
        self.assertEqual(audit.tests_from_raw(b"compiler crash exit101\n")["test_result_count"], 0)

    def test_mounted_labels_decode_and_only_coalesce_adjacent_duplicates(self):
        raw = ('present window=1 label="English" revision=2\n'
               'present window=1 label="English" revision=2\n'
               'present window=1 label="Français" revision=3\n'
               'present window=1 label="English" revision=4\n'
               'present window=2 label="A \\"quote\\"" revision=4\n').encode()
        self.assertEqual(audit.labels_from_raw(raw), {"1": ["English", "Français", "English"], "2": ['A "quote"']})

    def test_original_base_to_final_patch_has_independent_expected_text(self):
        class Fake:
            def read(self, name):
                return {"original-proposal/base/a.rs": b"old\r\n", "owned-lf/a.rs": b"new\n"}[name]
        result = audit.final_patch(Fake(), [{"path": "a.rs", "base": {"bytes": 5}}])
        self.assertEqual(result, b"diff --git a/a.rs b/a.rs\n--- a/a.rs\n+++ b/a.rs\n@@ -1 +1 @@\n-old\n+new\n")

    def test_new_file_patch_has_no_old_source(self):
        class Fake:
            def read(self, name):
                self_path = name
                assert self_path == "owned-lf/new.rs"
                return b"new\n"
        self.assertEqual(audit.final_patch(Fake(), [{"path": "new.rs", "base": None}]),
            b"diff --git a/new.rs b/new.rs\nnew file mode 100644\n--- /dev/null\n+++ b/new.rs\n@@ -0,0 +1 @@\n+new\n")

    def test_index_raw_bytes_and_stage_zero(self):
        reader = audit.Reader(Path.cwd(), "index")
        name = audit.PREFIX + "/raw.json"
        row = ("100644 " + "0" * 40 + " 0\t" + name + "\0").encode()
        with patch.object(reader, "git", return_value=row):
            self.assertEqual(reader.paths(), {"raw.json"})
        with patch.object(reader, "git", return_value=row.replace(b" 0\t", b" 1\t")):
            with self.assertRaises(ValueError):
                reader.paths()
        with patch.object(reader, "git", return_value=b"raw\r\n") as command:
            self.assertEqual(reader.read("raw.json"), b"raw\r\n")
            command.assert_called_once_with("show", ":" + name)

    def test_head_reads_source_without_line_end_conversion(self):
        reader = audit.Reader(Path.cwd(), "head")
        with patch.object(reader, "git", return_value=b"rust\r\n") as command:
            self.assertEqual(reader.project("crates/a.rs"), b"rust\r\n")
            command.assert_called_once_with("show", "HEAD:crates/a.rs")
        row = ("120000 blob " + "0" * 40 + "\t" + audit.PREFIX + "/bad\0").encode()
        with patch.object(reader, "git", return_value=row):
            with self.assertRaises(ValueError):
                reader.paths()

    def test_unsafe_path_rejected(self):
        for name in ("../escape", "/absolute", "a//b", "a/./b", "a\\b", "C:/path"):
            with self.assertRaises(ValueError):
                audit.safe(name)

    def test_fixed_manifest_tamper_rejected_before_source_reads(self):
        with patch.object(audit.Reader, "read", return_value=b"{}"), patch.object(audit.Reader, "project") as source:
            with self.assertRaises(ValueError):
                audit.verify(Path.cwd())
            source.assert_not_called()


if __name__ == "__main__":
    unittest.main()
