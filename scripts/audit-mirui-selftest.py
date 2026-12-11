"""Offline meaningful identity-reader fixtures; no network, upstream code, Cargo or native UI."""
from datetime import datetime, timezone
import importlib.util
from pathlib import Path
import unittest
from unittest.mock import patch

spec = importlib.util.spec_from_file_location("mirui_audit_tested", Path(__file__).with_name("audit-mirui.py"))
audit = importlib.util.module_from_spec(spec)
spec.loader.exec_module(audit)


class Fixtures(unittest.TestCase):
    def release(self, tag, **extra):
        return {"tag_name": tag, "draft": False, "prerelease": False, "published_at": "2026-12-10T00:00:00Z", **extra}

    def select(self, items, latest):
        return audit.selected_release(items, latest, datetime(2026, 12, 12, tzinfo=timezone.utc),
                                      datetime(2026, 12, 11, 15, 37, tzinfo=timezone.utc))

    def test_latest_stable_and_prerelease_future_filtered(self):
        latest = self.release("v0.61.1")
        self.assertEqual(self.select([self.release("v0.60"), latest,
                                      self.release("v0.62.0", prerelease=True),
                                      self.release("v0.63.0", published_at="2026-12-12T00:00:00Z")], latest), latest)

    def test_duplicate_and_unknown_stable_are_rejected(self):
        latest = self.release("v0.61.1")
        for items in ([latest, dict(latest)], [latest, self.release("stable")]):
            with self.assertRaises(ValueError):
                self.select(items, latest)

    def test_missing_publication_and_latest_conflict_are_rejected(self):
        latest = self.release("v0.61.1")
        for items, official in (([self.release("v0.61.1", published_at=None)], latest),
                                ([latest], self.release("v0.60.0"))):
            with self.assertRaises(ValueError):
                self.select(items, official)

    def test_known_git_hashes(self):
        self.assertEqual(audit.object_sha("blob", b"hello\n"), "ce013625030ba8dba906f756967f9e9ca394464a")
        self.assertEqual(audit.object_sha("tree", b""), "4b825dc642cb6eb9a060e54bf8d69288fbee4904")

    def test_linked_graph_and_missing_orphan(self):
        blob = bytes.fromhex("ce013625030ba8dba906f756967f9e9ca394464a")
        child = b"100644 readme\0" + blob
        child_id = audit.object_sha("tree", child)
        raw = b"40000 docs\0" + bytes.fromhex(child_id)
        root = audit.object_sha("tree", raw)
        bodies = {root: raw, child_id: child}
        graph = audit.complete_graph(root, bodies)
        self.assertEqual(graph["docs/readme"], {"path": "docs/readme", "mode": "100644", "type": "blob", "sha": blob.hex()})
        for wrong in ({root: raw}, {**bodies, audit.object_sha("tree", b""): b""}):
            with self.assertRaises(ValueError):
                audit.complete_graph(root, wrong)

    def test_tree_batch_tamper_and_truncation(self):
        body = b"100644 readme\0" + bytes.fromhex("ce013625030ba8dba906f756967f9e9ca394464a")
        sha = audit.object_sha("tree", body)
        raw = f"{sha} tree {len(body)}\n".encode() + body + b"\n"
        self.assertEqual(audit.tree_bodies(raw), {sha: body})
        for bad in (raw[:-1], raw.replace(b"readme", b"Readme"), raw + raw):
            with self.assertRaises(ValueError):
                audit.tree_bodies(bad)

    def test_safe_paths_reject_traversal(self):
        self.assertEqual(audit.safe_name("official/objects/tree.raw"), "official/objects/tree.raw")
        for name in ("", "../escape", "a//b", "a/./b", "/root", "C:/root", "a\\b"):
            with self.assertRaises(ValueError):
                audit.safe_name(name)

    def test_index_reader_raw_and_unmerged_rejection(self):
        reader = audit.Reader(Path.cwd(), "index")
        name = "evidence/parity/mirui/official.raw"
        row = ("100644 " + "0" * 40 + " 0\t" + name + "\0").encode()
        with patch.object(reader, "git", return_value=row):
            self.assertEqual(reader.paths(), {"official.raw"})
        with patch.object(reader, "git", return_value=row.replace(b" 0\t", b" 2\t")):
            with self.assertRaises(ValueError):
                reader.paths()
        with patch.object(reader, "git", return_value=b"raw\r\n") as command:
            self.assertEqual(reader.read("official.raw"), b"raw\r\n")
            command.assert_called_once_with("show", ":" + name)

    def test_head_reader_uses_commit_bytes_and_rejects_symlink(self):
        reader = audit.Reader(Path.cwd(), "head")
        row = ("100644 blob " + "0" * 40 + "\tevidence/parity/mirui/official.raw\0").encode()
        with patch.object(reader, "git", return_value=row):
            self.assertEqual(reader.paths(), {"official.raw"})
        with patch.object(reader, "git", return_value=row.replace(b"100644", b"120000")):
            with self.assertRaises(ValueError):
                reader.paths()
        with patch.object(reader, "git", return_value=b"head\r\n") as command:
            self.assertEqual(reader.read("official.raw"), b"head\r\n")
            command.assert_called_once_with("show", "HEAD:evidence/parity/mirui/official.raw")


if __name__ == "__main__":
    unittest.main()
