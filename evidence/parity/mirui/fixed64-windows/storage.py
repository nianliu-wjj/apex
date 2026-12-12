"""Exact independent UI-auditor storage implementation; no UI-specific rules.

Implementation bytes are extracted verbatim from the validated auditor.
See storage-provenance.json and the independent actual Git fixture records.
"""

from hashlib import sha1, sha256
from pathlib import Path, PurePosixPath
import re
import stat
import subprocess

def safe_relative_path(name):
    if not isinstance(name, str) or not name or any(ord(char) < 32 for char in name):
        return False
    path = PurePosixPath(name)
    return (not path.is_absolute() and path.as_posix() == name
            and not {".", ".."}.intersection(name.split("/"))
            and "\\" not in name and ":" not in name)


def decode_batch(raw, requested):
    """Validate the complete raw cat-file protocol and each canonical blob ID."""
    result = {}
    offset = 0
    for oid in requested:
        end = raw.find(b"\n", offset)
        if end < 0 or end - offset > 128:
            raise ValueError("missing or oversized cat-file header")
        header = raw[offset:end].decode("ascii")
        match = re.fullmatch(r"([0-9a-f]{40}|[0-9a-f]{64}) blob (0|[1-9][0-9]*)", header)
        if match is None or match[1] != oid:
            raise ValueError("cat-file object identity/type mismatch")
        size = int(match[2])
        start = end + 1
        stop = start + size
        if stop >= len(raw) or raw[stop:stop + 1] != b"\n":
            raise ValueError("cat-file payload length/terminator mismatch")
        data = raw[start:stop]
        object_bytes = b"blob " + str(size).encode("ascii") + b"\0" + data
        digest = (sha1 if len(oid) == 40 else sha256)(object_bytes).hexdigest()
        if digest != oid:
            raise ValueError("cat-file canonical object hash mismatch")
        result[oid] = data
        offset = stop + 1
    if offset != len(raw):
        raise ValueError("unexpected trailing cat-file bytes")
    return result


class ArchiveStorage:
    """Read one metadata snapshot, then cache raw blobs by immutable object ID."""

    def __init__(self, root, archive, storage, revision="HEAD"):
        self.root = Path(root).resolve()
        self.archive = Path(archive).absolute()
        self.prefix = self.archive.relative_to(self.root).as_posix()
        if not safe_relative_path(self.prefix):
            raise ValueError("unsafe archive prefix")
        self.storage = storage
        self.revision = revision
        self.resolved_tree_oid = None
        self.entries = {}
        self.cache = {}
        self.git_calls = []
        if storage == "index":
            raw = self.git(["ls-files", "--stage", "-z"])
        elif storage == "head":
            tree = self.git(["rev-parse", "--verify", revision + "^{tree}"]).strip()
            if re.fullmatch(rb"[0-9a-f]{40}|[0-9a-f]{64}", tree) is None:
                raise ValueError("invalid resolved Git tree identity")
            self.resolved_tree_oid = tree.decode("ascii")
            raw = self.git(["ls-tree", "-r", "-z", "--full-tree", self.resolved_tree_oid])
        elif storage == "worktree":
            return
        else:
            raise ValueError("unknown storage")
        if raw and not raw.endswith(b"\0"):
            raise ValueError("Git enumeration lacks NUL terminator")
        for item in raw.split(b"\0")[:-1]:
            metadata, path_raw = item.split(b"\t", 1)
            path = path_raw.decode("utf-8")
            fields = metadata.decode("ascii").split(" ")
            if storage == "index":
                mode, oid, stage = fields
                kind = "blob"
            else:
                mode, kind, oid = fields
                stage = "0"
            if re.fullmatch(r"[0-9a-f]{40}|[0-9a-f]{64}", oid) is None:
                raise ValueError("invalid enumerated Git object identity")
            self.entries.setdefault(path, []).append((mode, kind, oid, stage))

    def git(self, arguments, data=None):
        self.git_calls.append(arguments)
        completed = subprocess.run(["git", "--no-replace-objects", *arguments],
                                   cwd=self.root, input=data, stdout=subprocess.PIPE,
                                   stderr=subprocess.PIPE, check=True)
        return completed.stdout

    def entry(self, name):
        if not safe_relative_path(name):
            raise ValueError("unsafe relative file identity: " + str(name))
        rows = self.entries.get(name, [])
        if len(rows) != 1 or rows[0][3] != "0":
            raise ValueError("missing, duplicate or unmerged Git path: " + name)
        mode, kind, oid, _stage = rows[0]
        if mode not in {"100644", "100755"} or kind != "blob":
            raise ValueError("nonregular Git blob path: " + name)
        return oid

    def preload(self, names):
        if self.storage == "worktree":
            return
        wanted = sorted({self.entry(name) for name in names} - self.cache.keys())
        if wanted:
            raw = self.git(["cat-file", "--batch"],
                           b"".join(oid.encode("ascii") + b"\n" for oid in wanted))
            self.cache.update(decode_batch(raw, wanted))

    def read_root(self, name):
        if not safe_relative_path(name):
            raise ValueError("unsafe relative file identity: " + str(name))
        if self.storage != "worktree":
            oid = self.entry(name)
            if oid not in self.cache:
                self.preload([name])
            return self.cache[oid]
        current = self.root
        for part in name.split("/"):
            current = current / part
            if current.is_symlink() or current.is_junction():
                raise ValueError("symlink/junction worktree path: " + name)
        if not stat.S_ISREG(current.stat().st_mode):
            raise ValueError("nonregular worktree file: " + name)
        if current.resolve().relative_to(self.root).as_posix() != name:
            raise ValueError("worktree path spelling/containment mismatch: " + name)
        return current.read_bytes()

    def read(self, name):
        if not safe_relative_path(name):
            raise ValueError("unsafe relative archive member: " + str(name))
        return self.read_root(self.prefix + "/" + name)

    def members(self):
        prefix = self.prefix + "/"
        if self.storage == "worktree":
            paths = []
            for path in self.archive.rglob("*"):
                if path.is_symlink() or path.is_junction():
                    raise ValueError("symlink/junction archive member")
                if path.is_file():
                    paths.append(path.relative_to(self.root).as_posix())
        else:
            paths = [name for name in self.entries if name.startswith(prefix)]
            for name in paths:
                self.entry(name)
        names = {name[len(prefix):] for name in paths}
        if any(not safe_relative_path(name) for name in names):
            raise ValueError("unsafe enumerated archive member")
        return names


