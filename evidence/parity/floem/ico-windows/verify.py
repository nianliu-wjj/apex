"""Read-only ICO core archive verification. No Cargo, native run, or fixture generation."""
from __future__ import annotations

import argparse
import difflib
from hashlib import sha256
import io
import json
from pathlib import Path, PurePosixPath
import re
import struct
import subprocess
import sys
import tarfile
import tomllib
import zlib

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PREFIX = HERE.relative_to(ROOT).as_posix()


def digest(data):
    return sha256(data).hexdigest()


def lf(data):
    return data.replace(b"\r\n", b"\n")


def safe(path):
    parsed = PurePosixPath(path)
    if parsed.is_absolute() or ".." in parsed.parts or "\\" in path:
        raise ValueError("Unsafe artifact path: " + path)
    return path


def git(*args, data=None):
    result = subprocess.run(["git", *args], cwd=ROOT, input=data,
                            stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    if result.returncode:
        raise ValueError(f"Git read failed ({result.returncode}): " + result.stderr.decode(errors="replace"))
    return result.stdout


class Store:
    def __init__(self, storage):
        self.storage = storage
        self.cache = {}
        self.objects = {}
        if storage == "worktree":
            self.paths = {item.relative_to(HERE).as_posix() for item in HERE.rglob("*") if item.is_file()}
            return
        output = git("ls-files", "-s", "-z", "--", PREFIX) if storage == "index" else git("ls-tree", "-r", "-z", "HEAD", "--", PREFIX)
        for record in output.split(b"\0"):
            if not record:
                continue
            metadata, raw_path = record.split(b"\t", 1)
            if storage == "index":
                mode, object_id, stage = metadata.decode().split()
                if stage != "0":
                    raise ValueError("Unmerged index artifact")
            else:
                mode, kind, object_id = metadata.decode().split()
                if kind != "blob":
                    raise ValueError("Expected Git blob")
            if mode not in ("100644", "100755"):
                raise ValueError("Unexpected Git artifact mode")
            path = raw_path.decode()
            if not path.startswith(PREFIX + "/"):
                raise ValueError("Git path outside evidence prefix")
            relative = safe(path[len(PREFIX) + 1:])
            if relative in self.objects:
                raise ValueError("Duplicate Git artifact")
            self.objects[relative] = object_id
        unique = sorted(set(self.objects.values()))
        payload = git("cat-file", "--batch", data=("\n".join(unique) + "\n").encode()) if unique else b""
        offset, blobs = 0, {}
        for expected in unique:
            end = payload.index(b"\n", offset)
            object_id, kind, size = payload[offset:end].decode().split()
            if object_id != expected or kind != "blob":
                raise ValueError("Unexpected Git batch object")
            start, stop = end + 1, end + 1 + int(size)
            if payload[stop:stop + 1] != b"\n":
                raise ValueError("Invalid Git batch framing")
            blobs[object_id] = payload[start:stop]
            offset = stop + 1
        if offset != len(payload):
            raise ValueError("Trailing Git batch bytes")
        self.cache = {path: blobs[object_id] for path, object_id in self.objects.items()}
        self.paths = set(self.cache)

    def get(self, path):
        safe(path)
        if path not in self.paths:
            raise ValueError(f"Missing {self.storage} artifact: {path}")
        if path not in self.cache:
            self.cache[path] = (HERE / path).read_bytes()
        return self.cache[path]

    def json(self, path):
        return json.loads(self.get(path))


def production(path, storage):
    safe(path)
    if storage == "worktree":
        return (ROOT / path).read_bytes()
    return git("show", (":" if storage == "index" else "HEAD:") + path)


def png_pixels(data):
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        raise ValueError("Fixture PNG signature")
    offset, compressed, dimensions = 8, b"", None
    while offset < len(data):
        size = struct.unpack(">I", data[offset:offset + 4])[0]
        kind, payload = data[offset + 4:offset + 8], data[offset + 8:offset + 8 + size]
        crc = struct.unpack(">I", data[offset + 8 + size:offset + 12 + size])[0]
        if zlib.crc32(kind + payload) != crc:
            raise ValueError("Fixture PNG CRC")
        if kind == b"IHDR":
            width, height, depth, color, compression, filtering, interlace = struct.unpack(">IIBBBBB", payload)
            if (depth, color, compression, filtering, interlace) != (8, 6, 0, 0, 0):
                raise ValueError("Unexpected independent PNG fixture mode")
            dimensions = width, height
        elif kind == b"IDAT":
            compressed += payload
        offset += size + 12
    if dimensions is None:
        raise ValueError("Fixture lacks IHDR")
    width, height = dimensions
    raw = zlib.decompress(compressed)
    stride = width * 4 + 1
    if len(raw) != height * stride or any(raw[y * stride] != 0 for y in range(height)):
        raise ValueError("Fixture PNG scanline contract")
    return dimensions, b"".join(raw[y * stride + 1:(y + 1) * stride] for y in range(height))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--storage", choices=("worktree", "index", "head"), default="worktree")
    parser.add_argument("--source", choices=("worktree", "index", "head"), default="worktree")
    args = parser.parse_args()
    checks = []

    def require(name, condition):
        checks.append((name, bool(condition)))

    try:
        store = Store(args.storage)
        raw_manifest = store.get("manifest.json")
        manifest = json.loads(raw_manifest)
        entries = manifest["artifacts"]
        require("manifest bytes match manifest.sha256", store.get("manifest.sha256").decode().strip().split() == [digest(raw_manifest), "manifest.json"])
        expected = {safe(row["path"]) for row in entries} | {"manifest.json", "manifest.sha256"}
        require("exact artifact membership", expected == store.paths and len(expected) == len(entries) + 2)
        require("artifact count/bytes", manifest["artifact_count"] == len(entries) and manifest["artifact_bytes"] == sum(row["bytes"] for row in entries))
        require("no EXE/generated cache", not any(path.lower().endswith(".exe") or "__pycache__" in PurePosixPath(path).parts for path in store.paths))
        for row in entries:
            data = store.get(row["path"])
            require("artifact identity: " + row["path"], len(data) == row["bytes"] and digest(data) == row["sha256"])
        for line in store.get("initial-proposal/artifact-lock.sha256").decode().splitlines():
            expected_hash, path = line.split("  ", 1)
            require("original proposal lock: " + path, digest(store.get("initial-proposal/" + safe(path))) == expected_hash)
        proposal = store.json("initial-proposal/proposal-identity.json")
        source = store.json("source-manifest.json")
        texts = [row for row in source["files"] if row["kind"] == "text"]
        binaries = [row for row in source["files"] if row["kind"] == "binary"]
        require("owned8 text+3 binary", len(texts) == source["text_paths"] == 8 and len(binaries) == source["binary_paths"] == 3)
        owned_results = []
        for row in source["files"]:
            original = store.get("source/raw/" + row["path"])
            require("original owned raw: " + row["path"], len(original) == row["raw_bytes"] and digest(original) == row["raw_sha256"])
            current = production(row["path"], args.source)
            if row["kind"] == "text":
                normalized = store.get("source/lf/" + row["path"])
                matched = len(lf(current)) == row["lf_bytes"] and digest(lf(current)) == row["lf_sha256"]
                require("saved owned LF: " + row["path"], lf(original) == normalized and digest(normalized) == row["lf_sha256"])
            else:
                matched = current == original
            require("production owned LF/bytes: " + row["path"], matched)
            owned_results.append({"path": row["path"], "matches": matched})
        captured_baseline = {row["path"]: row for row in proposal["base_source_files"]}
        for row in source["base_files"]:
            raw = store.get("base/lf/" + row["path"])
            capture = captured_baseline[row["path"]]
            require("Git base equals captured baseline LF: " + row["path"], digest(raw) == row["lf_sha256"] == capture["lf_sha256"] and len(raw) == row["lf_bytes"] == capture["lf_bytes"])
        changed = [row["path"] for row in texts if lf(store.get("initial-proposal/files/" + row["path"])) != store.get("source/lf/" + row["path"])]
        require("only ICO test changed from candidate", changed == source["initial_to_final_changed_text_paths"] == ["crates/apex-assets/tests/ico.rs"])

        def expected_patch(base, absent):
            chunks = []
            for row in texts:
                path = row["path"]
                old = b"" if path in absent else lf(store.get(base + "/" + path))
                new = store.get("source/lf/" + path)
                if old == new:
                    continue
                chunks.append(f"diff --git a/{path} b/{path}\n")
                if path in absent:
                    chunks.append("new file mode 100644\n")
                chunks.extend(difflib.unified_diff(old.decode().splitlines(keepends=True), new.decode().splitlines(keepends=True),
                    fromfile="/dev/null" if path in absent else "a/" + path, tofile="b/" + path))
            return "".join(chunks).encode()

        require("final minimal text patch", store.get("final.patch") == expected_patch("base/lf", {proposal["new_test"]}))
        require("initial-to-final actual patch", store.get("initial-to-final.patch") == expected_patch("initial-proposal/files", set()))
        patch_checks = store.json("patch-validation/checks.json")
        require("two read-only reverse checks zero", len(patch_checks) == 2 and all(row["exit_code"] == 0 and "--check" in row["command"] and "--reverse" in row["command"] for row in patch_checks))
        for row in patch_checks:
            for stream in ("stdout", "stderr"):
                require("patch raw: " + row["name"] + ":" + stream, digest(store.get("patch-validation/" + row["name"] + "." + stream + ".txt")) == row[stream + "_sha256"])
        snapshots = []
        totals = []
        for number in (1, 2):
            folder = f"raw/round-{number:03d}/"
            before, after = store.json(folder + "source-before.json"), store.json(folder + "source-after.json")
            require(f"round{number} historical673 source stable", len(before) == len(after) == 673 and before == after)
            snapshots.append(after)
            commands = store.json(folder + "checks.json")
            require(f"round{number} actual exits", [row["exit_code"] for row in commands] == ([101] if number == 1 else [0, 0, 0]))
            for row in commands:
                require(f"round{number} exact raw: " + row["name"], row["source_unchanged"] and digest(store.get(folder + row["name"] + ".txt")) == row["raw_sha256"])
            text = store.get(folder + "assets-tests.txt").decode()
            programs = [tuple(map(int, match.groups())) for match in re.finditer(
                r"test result: (?:ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored; (\d+) measured; (\d+) filtered out", text)]
            total = sum(row[0] for row in programs), sum(row[1] for row in programs), sum(row[2] for row in programs), len(programs)
            require(f"round{number} actual test totals", total == ((11, 1, 0, 5) if number == 1 else (17, 0, 0, 8)))
            totals.append(total)
        for row in texts:
            if row["recorded_in_test_snapshot"]:
                require("owned final tied to historical snapshot: " + row["path"], snapshots[1][row["path"]] == row["raw_sha256"])
        require("historical change only fixed test", [path for path in snapshots[0] if snapshots[0][path] != snapshots[1][path]] == ["crates/apex-assets/tests/ico.rs"])
        bitmap = store.get("support/bitmap.rs")
        require("Bitmap static Eq uses Arc identity", b"Arc::ptr_eq(&self.0, &other.0)" in bitmap and digest(bitmap) == snapshots[1]["crates/apex-scene/src/bitmap.rs"])

        fixtures = store.json("initial-proposal/fixture-identity.json")
        expected_rgba = bytes(fixtures["expected_rgba"])
        require("independent fixture generator", fixtures["generator"] == "Python stdlib struct/zlib; no image crate encoder or decoder")
        for row in fixtures["fixtures"]:
            path = row["path"].removeprefix("files/")
            raw = store.get("source/raw/" + path)
            require("fixture original/production identity: " + path, raw == store.get("initial-proposal/" + row["path"]) and len(raw) == row["bytes"] and digest(raw) == row["sha256"])
            require("ICO one-entry directory: " + path, raw[:6] == b"\0\0\1\0\1\0" and struct.unpack("<II", raw[14:22]) == (len(raw) - 22, 22))
        png = store.get("source/raw/crates/apex-assets/tests/fixtures/swatch-png.ico")[22:]
        size, pixels = png_pixels(png)
        require("independent PNG fixture expected pixels", size == (2, 2) and pixels == expected_rgba)
        oversized = store.get("source/raw/crates/apex-assets/tests/fixtures/oversized-png.ico")
        size, _ = png_pixels(oversized[22:])
        require("independent oversized axis mutant", size == (4097, 1) and oversized[6:8] == bytes((0, 1)))
        dib = store.get("source/raw/crates/apex-assets/tests/fixtures/swatch-dib.ico")[22:]
        require("independent DIB fixture header", struct.unpack("<IiiHH", dib[:16]) == (40, 2, 4, 1, 32))
        converted = bytearray()
        for y in (1, 0):
            for x in range(2):
                blue, green, red, alpha = dib[40 + (y * 2 + x) * 4:44 + (y * 2 + x) * 4]
                if dib[56 + y * 4] & (1 << (7 - x)):
                    alpha = 0
                converted.extend((red, green, blue, alpha))
        require("independent bottom-up DIB AND mask pixels", bytes(converted) == expected_rgba)

        dependency = store.json("dependency/identity.json")
        crate = store.get("dependency/image-0.25.10.crate")
        lock = store.get("dependency/Cargo.lock")
        packages = tomllib.loads(lock.decode())["package"]
        package = next(row for row in packages if row["name"] == "image" and row["version"] == "0.25.10")
        require("locked image0.25.10 crate checksum", len(crate) == 303647 and digest(crate) == "85ab80394333c02fe689eaf900ab500fbd0c2213da414687ebf995a65d5a6104" == package["checksum"] == dependency["crate_sha256"])
        require("Cargo.lock tied to historical snapshot", digest(lock) == dependency["cargo_lock_raw_sha256"] == snapshots[1]["Cargo.lock"])
        current_lock = production("Cargo.lock", args.source)
        require("production Cargo.lock LF unchanged", digest(lf(current_lock)) == dependency["cargo_lock_lf_sha256"] and len(lf(current_lock)) == dependency["cargo_lock_lf_bytes"] and dependency["cargo_lock_equal_to_base_lf"])
        with tarfile.open(fileobj=io.BytesIO(crate), mode="r:gz") as archive:
            for row in dependency["source_files"]:
                raw = store.get(row["archive_path"])
                require("installed image member/locked crate: " + row["path"], raw == archive.extractfile("image-0.25.10/" + row["path"]).read() and len(raw) == row["bytes"] and digest(raw) == row["sha256"])
            for name in ("LICENSE-APACHE", "LICENSE-MIT", ".cargo_vcs_info.json"):
                require("image package metadata: " + name, store.get("dependency/" + name) == archive.extractfile("image-0.25.10/" + name).read())
        image_features = tomllib.loads(store.get("dependency/source/Cargo.toml").decode())["features"]
        require("ICO composes BMP/PNG dependency features", image_features["ico"] == ["bmp", "png"])
        apex_image = tomllib.loads(store.get("source/lf/Cargo.toml").decode())["workspace"]["dependencies"]["image"]
        require("Apex enables existing image ICO", "ico" in apex_image["features"] and apex_image["version"] == "0.25.10")
        for row in store.json("upstream/identity.json")["files"]:
            require("frozen Floem anchor: " + row["path"], digest(store.get("upstream/" + row["path"])) == row["sha256"])
        summary = store.json("summary.json")
        require("no native/GPU/full-component/other-codec/Floem/FPS claim", all(summary[key] is False for key in ("native_ui_verified", "gpu_display_verified", "full_image_component_verified", "other_codecs_verified_by_ico_stage", "full_floem_verified", "frame_rate_acceptance", "archive_browser_or_cargo_or_native_executed", "production_modified_by_archive")))
        failures = [name for name, passed in checks if not passed]
        print(json.dumps({"passed": not failures, "read_only": True, "storage": args.storage, "source": args.source,
            "checks": len(checks), "failures": failures, "manifest_sha256": digest(raw_manifest),
            "artifacts": len(entries), "artifact_bytes": manifest["artifact_bytes"], "owned": owned_results,
            "initial_round_test_counts": totals[0], "final_round_test_counts": totals[1],
            "historical_source_count": 673, "current_global_sources_read": False,
            "git_actual_blob_paths": len(store.objects), "cargo_run": False, "native_run": False,
            "fixture_generator_run": False}, indent=2))
        return int(bool(failures))
    except (OSError, ValueError, KeyError, TypeError, struct.error, tarfile.TarError, zlib.error) as error:
        print(json.dumps({"passed": False, "read_only": True, "storage": args.storage, "source": args.source,
            "error": str(error), "cargo_run": False, "native_run": False, "fixture_generator_run": False}, indent=2))
        return 1


if __name__ == "__main__":
    sys.exit(main())
