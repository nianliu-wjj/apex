"""Read-only browser-reference verification from worktree or actual Git index/HEAD blobs."""
from __future__ import annotations

import argparse
import base64
from hashlib import sha256
import json
from pathlib import Path, PurePosixPath
import struct
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PREFIX = HERE.relative_to(ROOT).as_posix()
ORIGINAL_SHA = "f43ac8b4ee4504d2b0df4fb0fcb70c7f3f2252e9303bbc1a68eb63ee47920ae5"


def digest(data: bytes) -> str:
    return sha256(data).hexdigest()


def safe(path: str) -> str:
    parsed = PurePosixPath(path)
    if parsed.is_absolute() or ".." in parsed.parts or "\\" in path:
        raise ValueError("Unsafe archive path: " + path)
    return path


def git(*args: str, data: bytes | None = None) -> bytes:
    result = subprocess.run(["git", *args], cwd=ROOT, input=data,
                            stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    if result.returncode:
        raise ValueError(f"Git read failed ({result.returncode}): " + result.stderr.decode(errors="replace"))
    return result.stdout


class Store:
    def __init__(self, storage: str):
        self.storage = storage
        self.cache: dict[str, bytes] = {}
        self.objects: dict[str, str] = {}
        if storage == "worktree":
            self.paths = {item.relative_to(HERE).as_posix() for item in HERE.rglob("*") if item.is_file()}
            return
        output = git("ls-files", "-s", "-z", "--", PREFIX) if storage == "index" else git("ls-tree", "-r", "-z", "HEAD", "--", PREFIX)
        for record in output.split(b"\0"):
            if not record:
                continue
            metadata, raw_path = record.split(b"\t", 1)
            fields = metadata.decode().split()
            if storage == "index":
                mode, object_id, stage = fields
                if stage != "0":
                    raise ValueError("Unmerged index path")
            else:
                mode, kind, object_id = fields
                if kind != "blob":
                    raise ValueError("Expected Git blob")
            if mode not in ("100644", "100755"):
                raise ValueError("Unexpected Git artifact mode: " + mode)
            path = raw_path.decode()
            if not path.startswith(PREFIX + "/"):
                raise ValueError("Unexpected Git path outside archive")
            relative = safe(path[len(PREFIX) + 1:])
            if relative in self.objects:
                raise ValueError("Duplicate Git path")
            self.objects[relative] = object_id
        unique = sorted(set(self.objects.values()))
        payload = git("cat-file", "--batch", data=("\n".join(unique) + "\n").encode()) if unique else b""
        offset = 0
        blobs = {}
        for expected in unique:
            end = payload.index(b"\n", offset)
            object_id, kind, size = payload[offset:end].decode().split()
            if object_id != expected or kind != "blob":
                raise ValueError("Git batch returned unexpected object")
            start = end + 1
            stop = start + int(size)
            if payload[stop:stop + 1] != b"\n":
                raise ValueError("Invalid Git batch framing")
            blobs[object_id] = payload[start:stop]
            offset = stop + 1
        if offset != len(payload):
            raise ValueError("Unexpected trailing Git batch bytes")
        self.cache = {path: blobs[object_id] for path, object_id in self.objects.items()}
        self.paths = set(self.cache)

    def get(self, path: str) -> bytes:
        safe(path)
        if path not in self.paths:
            raise ValueError(f"Missing {self.storage} artifact: {path}")
        if path not in self.cache:
            self.cache[path] = (HERE / path).read_bytes()
        return self.cache[path]

    def json(self, path: str):
        return json.loads(self.get(path))


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--storage", choices=("worktree", "index", "head"), default="worktree")
    args = parser.parse_args()
    checks = []

    def require(name, passed):
        checks.append((name, bool(passed)))

    try:
        store = Store(args.storage)
        raw_manifest = store.get("manifest.json")
        manifest = json.loads(raw_manifest)
        require("formal manifest bytes match lock", store.get("manifest.sha256").decode().strip().split() == [digest(raw_manifest), "manifest.json"])
        entries = manifest["artifacts"]
        expected = {safe(row["path"]) for row in entries} | {"manifest.json", "manifest.sha256"}
        require("exact formal membership", expected == store.paths)
        require("unique formal entries", len(expected) == len(entries) + 2)
        require("formal metadata count/bytes", manifest["artifact_count"] == len(entries) and manifest["artifact_bytes"] == sum(row["bytes"] for row in entries))
        require("no dependency tree or generated cache", not any("node_modules" in PurePosixPath(path).parts or "__pycache__" in PurePosixPath(path).parts for path in store.paths))
        for row in entries:
            data = store.get(row["path"])
            require("formal raw identity: " + row["path"], len(data) == row["bytes"] and digest(data) == row["sha256"])

        original_raw = store.get("original/artifact-manifest.json")
        require("original manifest exact frozen bytes", digest(original_raw) == ORIGINAL_SHA)
        original = json.loads(original_raw)
        origins = store.json("origins.json")
        require("1169 original items / 12647979 bytes", len(original) == 1169 and sum(row["bytes"] for row in original) == 12647979)
        require("original scopes 870/299", sum(row["scope"] == "candidate" for row in original) == 870 and sum(row["scope"] == "output" for row in original) == 299)
        require("origins whole manifest membership", len(origins["items"]) == len(original) and [{key: row[key] for key in ("scope", "path", "bytes", "sha256")} for row in origins["items"]] == original)
        require("origins manifest lock", origins["original_manifest_sha256"] == ORIGINAL_SHA == manifest["original_manifest_sha256"])
        raw_paths = set()
        moved = 0
        for row in origins["items"]:
            path = safe(row["path"])
            if row["scope"] == "candidate":
                target = "raw-target/" + path
                if path.startswith("node_modules/"):
                    target = "raw-target/assets/" + path.removeprefix("node_modules/")
                    moved += 1
            elif row["scope"] == "output":
                target = "raw-output/" + path
            else:
                raise ValueError("Unknown original scope")
            require("origin mapped path: " + row["scope"] + ":" + path, row["archive_path"] == target)
            raw_paths.add(target)
            raw = store.get(target)
            require("original locked identity: " + row["scope"] + ":" + path, len(raw) == row["bytes"] and digest(raw) == row["sha256"])
        require("eight listed assets relocated", moved == 8 == origins["node_modules_asset_items_mapped"])
        require("exact raw-target/raw-output membership", raw_paths == {path for path in store.paths if path.startswith(("raw-target/", "raw-output/"))})
        for name in ("verification.json", "source-identity.json", "package-lock.json"):
            require("original metadata duplicate unchanged: " + name, store.get("original/" + name) == store.get("raw-target/" + name))

        verification = store.json("original/verification.json")
        run = store.json("raw-target/capture-results.json")
        source = store.json("original/source-identity.json")
        require("recorded 514 checks all pass", verification["reference_integrity_passed"] and len(verification["checks"]) == 514 and all(row["passed"] for row in verification["checks"]))
        require("thirty real captures /173 CLI operations", len(run["captures"]) == 30 and len(run["executions"]) == 173 and all(row["exit_code"] == 0 for row in run["executions"]))
        require("five sessions closed and traces stopped", sum("close" in row["command"] for row in run["executions"]) == 5 and sum("tracing-stop" in row["command"] for row in run["executions"]) == 5)
        for row in run["executions"]:
            saved = store.json("raw-target/checks/" + row["check"] + "/result.json")
            require("original CLI execution identity: " + row["check"], all(saved[key] == row[key] for key in saved))
        require("actual official fixed versions", (source["source_package"], source["vue"], source["cli"], source["cli_transitive_playwright"]) == ("naive-ui@2.45.3", "3.5.34", "0.1.26", "1.66.0-alpha-2026-12-10"))
        require("ignore scripts and 47 locked packages", source["npm_install"]["ignore_scripts"] and "ignore-scripts=true" in store.get("raw-target/.npmrc").decode() and len(source["npm_lock"]) == 47)
        require("no production/Cargo/build scripts originally", source["production_modified"] is False and source["cargo_executed"] is False and source["build_scripts_executed"] is False)
        require("Naive UMD frozen asset", digest(store.get("raw-target/assets/naive-ui/dist/index.prod.js")) == "990226fe05d6a6e533279a7ca6dc56c814dd6e41586db2a68de85be8637534f4")
        for item in source["frozen_installed_members"]:
            installed = item["installed"]
            suffix = installed["path"].replace("\\", "/").split("/node_modules/", 1)[1]
            raw = store.get("raw-target/assets/" + suffix)
            require("frozen Naive member identity: " + item["tar_member"], len(raw) == installed["bytes"] and digest(raw) == installed["sha256"])

        cases = store.json("raw-target/cases.json")
        require("six exact case names", [row["name"] for row in cases] == ["default", "rotated", "fractional", "gap-ink", "empty", "alpha0"])
        sizes = {"default": "32px auto", "rotated": "200px auto", "fractional": "34.3px auto", "gap-ink": "48px auto", "empty": "32px auto", "alpha0": "32px auto"}
        observations = []
        for scale in (1, 1.25, 1.5, 1.75, 2):
            directory = f"raw-output/dpi-{scale}/"
            config = store.json(f"raw-output/config-dpi-{scale}.json")
            require("deviceScale config: " + str(scale), config["browser"]["contextOptions"]["deviceScaleFactor"] == scale)
            font = store.json(directory + "platform-fonts.json")
            require("actual ArialMT DOM font probe: " + str(scale), font["fonts"]["fonts"] == [{"familyName": "Arial", "postScriptName": "ArialMT", "isCustomFont": False, "glyphCount": 31}])
            require("actual Edge CDP: " + str(scale), font["version"]["product"] == "Edg/158.0.4370.61" and font["version"]["revision"] == "@933a6f1fcbadb6aa7d2048f66b7228145e38e68d")
            activated = store.json(directory + "activated-under.json")
            require("actual underlying click after alpha0: " + str(scale), activated["clicks"] == 1 and activated["case"]["name"] == "alpha0")
            for case in cases:
                name = case["name"]
                capture = store.json(directory + name + ".json")
                tile = capture["tile"]
                png = store.get(directory + name + ".tile.png")
                rgba = store.get(directory + name + ".tile.rgba")
                frame = store.get(directory + name + ".frame.png")
                require(f"actual case/DPI: {scale}:{name}", capture["case"] == case and capture["deviceScale"] == scale)
                require(f"actual DOM size/hit transparency: {scale}:{name}", capture["mounted"]["backgroundSize"] == sizes[name] and capture["mounted"]["pointerEvents"] == "none" and capture["mounted"]["bounds"] == [8, 8, 320, 192])
                require(f"no component runtime errors: {scale}:{name}", capture["errors"] == [])
                require(f"original PNG/dataURL: {scale}:{name}", png == base64.b64decode(tile["dataURL"].split(",", 1)[1], validate=True))
                require(f"browser decoded RGBA: {scale}:{name}", rgba == base64.b64decode(tile["rgbaBase64"], validate=True) and len(rgba) == tile["width"] * tile["height"] * 4 == tile["bytes"])
                require(f"tile PNG dimensions: {scale}:{name}", png[:8] == b"\x89PNG\r\n\x1a\n" and struct.unpack(">II", png[16:24]) == (tile["width"], tile["height"]))
                require(f"actual hires screenshot: {scale}:{name}", frame[:8] == b"\x89PNG\r\n\x1a\n" and struct.unpack(">II", frame[16:24]) == (int(320 * scale), int(192 * scale)))
                nonzero = sum(rgba[index] != 0 for index in range(3, len(rgba), 4))
                require(f"actual alpha: {scale}:{name}", nonzero == tile["nonzeroAlpha"] and ((not any(rgba)) if name in ("empty", "alpha0") else nonzero > 0))
                require(f"recorded original tile identity: {scale}:{name}", capture["artifact_identity"] == {"tile_png": {"bytes": len(png), "sha256": digest(png)}, "tile_rgba": {"bytes": len(rgba), "sha256": digest(rgba)}})
            require("empty/alpha0 PNG and frame identical: " + str(scale), all(store.get(directory + "empty." + suffix) == store.get(directory + "alpha0." + suffix) for suffix in ("tile.png", "frame.png")))
            gap = store.json(directory + "gap-ink.json")
            rgba = store.get(directory + "gap-ink.tile.rgba")
            width, height = gap["tile"]["width"], gap["tile"]["height"]
            ink = sum(rgba[(y * width + x) * 4 + 3] != 0 for y in range(height) for x in range(width) if x >= 32 * scale)
            require("actual ink beyond nominal tile width into gap: " + str(scale), ink > 0)
            fractional = store.json(directory + "fractional.json")
            observations.append({"deviceScale": scale, "fractional_tile_px": [fractional["tile"]["width"], fractional["tile"]["height"]],
                "actual_background_size": fractional["mounted"]["backgroundSize"], "gap_ink_right_of_nominal_width": ink, "browser": font["version"]})
        require("observations exactly match original verification", observations == verification["observations"])

        require("original browser session list empty", store.json("raw-target/checks/905-session-list/stdout.log")["browsers"] == [])
        final_process = store.json("raw-target/cleanup-confirmation-final.json")
        listener = store.json("raw-target/cleanup-listener-verification.json")
        require("original explicit server stop succeeded", store.json("raw-target/cleanup-stop-result.json")["exit_code"] == 0)
        require("original PID 36636 inactive and browsers closed", final_process["server_pid"] == 36636 and final_process["process_active"] is False and final_process["exit_code"] == 4294967295 and final_process["named_browser_sessions"] == [])
        require("original PID absent/port no listener", listener["exit_code"] == 0 and listener["ProcessObserved"] is False and listener["ListenerCount"] == 0)
        before = store.json("raw-target/verification-before-confirmation.json")
        require("512 earlier checks plus final cleanup, not recapture", len(before["checks"]) == 512 and digest(store.get("raw-target/verification-before-confirmation.json")) == verification["capture_integrity_source"]["sha256"] and verification["finalization_scope"] == "metadata-only cleanup confirmation; capture checks and unchanged output hashes retained from previous complete audit")
        require("907 final metadata record", store.json("raw-target/checks/907-final-cleanup-confirmation/result.json")["exit_code"] == 0)
        require("original bootstrap failure preserved", "raw-target/checks/013-real-capture/bootstrap-result.json" in store.paths and "raw-target/checks/013-real-capture/bootstrap-output.log" in store.paths)
        require("known raw failures preserved", all("raw-target/checks/" + name + "/" + stream + ".log" in store.paths for name in ("010-fonts-cdp", "014-real-capture", "023-platform-fonts-dpi-1", "026-real-capture-fixed", "903-prepare-configs") for stream in ("stdout", "stderr")))
        require("no Apex/native/frame-rate/physical/full parity claim", all(value is False for value in verification["boundaries"].values()))
        failures = [name for name, passed in checks if not passed]
        print(json.dumps({"passed": not failures, "read_only": True, "storage": args.storage,
            "checks": len(checks), "failures": failures, "manifest_sha256": digest(raw_manifest),
            "formal_artifacts": len(entries), "formal_artifact_bytes": manifest["artifact_bytes"],
            "original_items": len(original), "original_bytes": sum(row["bytes"] for row in original),
            "captured_cases": 30, "cli_operations": 173, "original_recorded_checks": 514,
            "git_actual_blob_paths": len(store.objects), "browser_run": False, "npm_run": False,
            "cargo_run": False, "native_run": False}, indent=2))
        return int(bool(failures))
    except (OSError, ValueError, KeyError, TypeError, struct.error) as error:
        print(json.dumps({"passed": False, "read_only": True, "storage": args.storage,
                          "error": str(error), "browser_run": False, "npm_run": False,
                          "cargo_run": False, "native_run": False}, indent=2))
        return 1


if __name__ == "__main__":
    sys.exit(main())
