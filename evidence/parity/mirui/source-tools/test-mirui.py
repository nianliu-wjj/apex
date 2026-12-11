"""Handwritten stable-selection, Git object and inert ZIP fixtures. No network or Git commands."""
from datetime import datetime, timezone
from io import BytesIO
import importlib.util
from pathlib import Path
import unittest
from unittest.mock import patch
import zipfile

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("mirui_acquisition_under_test", HERE / "acquire-mirui.py")
acquire = importlib.util.module_from_spec(spec)
spec.loader.exec_module(acquire)
identity_spec = importlib.util.spec_from_file_location("mirui_identity_under_test", HERE / "verify-identity.py")
identity_check = importlib.util.module_from_spec(identity_spec)
identity_spec.loader.exec_module(identity_check)
CUTOFF = datetime(2026, 12, 12, tzinfo=timezone.utc)
OBSERVED = datetime(2026, 12, 11, 15, tzinfo=timezone.utc)


def release(tag, date="2026-12-11T11:52:24Z", **changes):
    return {"tag_name": tag, "published_at": date, "draft": False, "prerelease": False, **changes}


class StableSelection(unittest.TestCase):
    def test_two_and_three_part_stable_tags_are_ordered_without_rewriting_original_tag(self):
        rows = [release("v0.57"), release("v0.61.0"), release("v0.61.1")]
        selected = acquire.select_release(rows, rows[-1], CUTOFF, OBSERVED)
        self.assertEqual(selected["status"], "verified_official_stable_release_metadata")
        self.assertEqual(selected["selected_release"]["tag_name"], "v0.61.1")
        self.assertEqual(acquire.stable_version("v0.57"), (0, 57, 0))

    def test_drafts_and_prereleases_cannot_become_latest_stable(self):
        stable = release("v0.61.1")
        rows = [stable, release("v0.62.0", draft=True), release("v0.63.0", prerelease=True)]
        self.assertEqual(acquire.select_release(rows, stable, CUTOFF, OBSERVED)["selected_release"], stable)

    def test_future_observation_and_exclusive_cutoff_are_respected(self):
        stable = release("v0.61.1")
        rows = [stable, release("v0.62.0", "2026-12-11T16:00:00Z"), release("v0.63.0", "2026-12-12T00:00:00Z")]
        self.assertEqual(acquire.select_release(rows, None, CUTOFF, OBSERVED)["selected_release"], stable)

    def test_unknown_stable_tag_or_missing_publish_time_is_not_silently_skipped(self):
        for unknown in (release("nightly"), release("v0.62.0", published_at=None)):
            result = acquire.select_release([release("v0.61.1"), unknown], None, CUTOFF, OBSERVED)
            self.assertEqual(result["status"], "unresolved_stable_release_version_or_publish_identity")

    def test_duplicate_highest_version_remains_unresolved(self):
        result = acquire.select_release([release("v0.61.1"), release("0.61.1")], None, CUTOFF, OBSERVED)
        self.assertEqual(result["status"], "unresolved_duplicate_highest_version")

    def test_official_latest_conflict_and_no_stable_release_remain_unresolved(self):
        rows = [release("v0.61.0"), release("v0.61.1")]
        self.assertEqual(acquire.select_release(rows, rows[0], CUTOFF, OBSERVED)["status"],
                         "unresolved_official_latest_and_highest_stable_conflict")
        self.assertEqual(acquire.select_release([], None, CUTOFF, OBSERVED)["status"],
                         "unresolved_no_official_stable_release_before_cutoff")


class GitObjects(unittest.TestCase):
    def test_independent_known_empty_tree_and_hello_blob_hashes(self):
        self.assertEqual(acquire.git_sha("tree", b""), "4b825dc642cb6eb9a060e54bf8d69288fbee4904")
        self.assertEqual(acquire.git_sha("blob", b"hello\n"), "ce013625030ba8dba906f756967f9e9ca394464a")

    def test_complete_nul_listing_preserves_unicode_paths_and_git_modes(self):
        raw = ("100644 blob ce013625030ba8dba906f756967f9e9ca394464a\t中文.rs\0"
               "120000 blob ce013625030ba8dba906f756967f9e9ca394464a\tlink\0").encode()
        rows = acquire.parse_listing(raw)
        self.assertEqual([(row["path"], row["mode"]) for row in rows], [("中文.rs", "100644"), ("link", "120000")])
        for invalid in (raw[:-1], raw + raw):
            with self.assertRaises(ValueError):
                acquire.parse_listing(invalid)

    def test_tree_batch_hash_count_duplicates_and_truncation(self):
        sha = "4b825dc642cb6eb9a060e54bf8d69288fbee4904"
        raw = f"{sha} tree 0\n\n".encode()
        acquire.verify_batch(raw, {sha})
        for invalid, expected in ((raw[:-1], {sha}), (raw + raw, {sha}), (raw, {sha, "0" * 40}),
                                  (raw.replace(b"tree 0", b"blob 0"), {sha})):
            with self.assertRaises(ValueError):
                acquire.verify_batch(invalid, expected)


class InertZip(unittest.TestCase):
    def zipped(self, names):
        memory = BytesIO()
        with zipfile.ZipFile(memory, "w") as archive:
            for name in names:
                archive.writestr(name, b"hello\n")
        memory.seek(0)
        return zipfile.ZipFile(memory)

    def test_complete_exact_blob_set(self):
        with self.zipped(["mirui-fixed/src/lib.rs", "mirui-fixed/LICENSE"]) as archive:
            members = acquire.zip_members(archive, {"src/lib.rs": {}, "LICENSE": {}})
            self.assertEqual(set(members), {"src/lib.rs", "LICENSE"})

    def test_unsafe_paths_mixed_roots_or_missing_blobs_are_rejected(self):
        for names, expected in ((["mirui-fixed/../escape"], {"../escape": {}}),
                                (["mirui-fixed/a\\b"], {"a\\b": {}}),
                                (["/absolute/src.rs"], {"absolute/src.rs": {}}),
                                (["mirui-fixed/C:drive"], {"C:drive": {}}),
                                (["one/src.rs", "two/lib.rs"], {"src.rs": {}, "lib.rs": {}}),
                                (["mirui-fixed/src.rs"], {"src.rs": {}, "missing.rs": {}})):
            with self.zipped(names) as archive, self.assertRaises(ValueError):
                acquire.zip_members(archive, expected)

    def test_upstream_functions_are_never_called_by_fixture_tests(self):
        with patch.object(acquire, "urlopen", side_effect=AssertionError("network forbidden")), \
                patch.object(acquire.subprocess, "run", side_effect=AssertionError("subprocess forbidden")):
            self.assertEqual(acquire.stable_version("v0.61.1"), (0, 61, 1))
            self.assertEqual(acquire.git_sha("tree", b""), "4b825dc642cb6eb9a060e54bf8d69288fbee4904")


class CompleteTreeLinkage(unittest.TestCase):
    def fixture(self):
        blob = "ce013625030ba8dba906f756967f9e9ca394464a"
        child = b"100644 hello.rs\0" + bytes.fromhex(blob)
        child_sha = acquire.git_sha("tree", child)
        root = b"40000 src\0" + bytes.fromhex(child_sha)
        root_sha = acquire.git_sha("tree", root)
        return root_sha, child_sha, blob, {root_sha: root, child_sha: child}

    def test_full_graph_rebuilds_paths_modes_and_nested_blob(self):
        root, child, blob, bodies = self.fixture()
        graph = identity_check.complete_graph(root, bodies)
        self.assertEqual(graph, {"src": {"path": "src", "mode": "040000", "type": "tree", "sha": child},
            "src/hello.rs": {"path": "src/hello.rs", "mode": "100644", "type": "blob", "sha": blob}})

    def test_missing_or_orphan_tree_body_cannot_pass_as_complete(self):
        root, child, _, bodies = self.fixture()
        for invalid in ({root: bodies[root]}, {**bodies, "4b825dc642cb6eb9a060e54bf8d69288fbee4904": b""}):
            with self.assertRaises(ValueError):
                identity_check.complete_graph(root, invalid)

    def test_batch_body_hash_tampering_is_rejected(self):
        raw = b"4b825dc642cb6eb9a060e54bf8d69288fbee4904 tree 0\n\n"
        self.assertEqual(identity_check.tree_bodies(raw), {"4b825dc642cb6eb9a060e54bf8d69288fbee4904": b""})
        with self.assertRaises(ValueError):
            identity_check.tree_bodies(raw.replace(b"tree 0\n\n", b"tree 1\nx\n"))


if __name__ == "__main__":
    unittest.main()
