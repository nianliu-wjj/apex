"""Read-only, offline audit of the frozen Windows Edge debug reference.

Only worktree reads and actual Git index/HEAD blob reads are supported. This
program never invokes browser capture, old helpers, a server, or a Git mutation.
Run with python -B; stdout is the complete machine-readable result.
"""
import argparse
import base64
from collections import Counter
from datetime import datetime
from hashlib import sha256
import json
import os
from pathlib import Path, PurePosixPath
import re
import struct
import subprocess
import sys
import zlib

PREFIX = "evidence/parity/watermark/debug-browser-windows"
SOURCE_MANIFEST_SHA256 = "062d197dbdb62e41f12a50c27368f9d5a342ae02a055767d669b9f8be94ab162"
SOURCE_ARTIFACT_COUNT = 215
SEAL_MEMBER_COUNT = 221
CASE_NAMES = ("empty-zero", "empty-ninety", "empty-forty-five", "empty-negative-ninety",
              "alpha-zero", "alpha-ninety", "newline-zero", "cross-empty-ninety")
ORIGINAL_ROOT = "D:\\apex\\target\\reference\\watermark-debug-browser-root\\run-001"
CLI = ["C:/nodejs/node.exe", "C:/nodejs/node_modules/npm/bin/npx-cli.js", "--prefix",
       "D:\\apex\\target\\reference\\watermark-browser-reference-proposed", "--no-install", "playwright-cli"]
SESSION = "apex-wm-debug-20261212"
SOURCE_ASSETS = {
    "vendor/naive.js": (2236743, "990226fe05d6a6e533279a7ca6dc56c814dd6e41586db2a68de85be8637534f4"),
    "vendor/vue.js": (164101, "fc75657124c97f32cdfd94126c1c6bb71047e315f1cef52c3eec401db269e920"),
    "index.html": (367, "a921c8db12e44e7646a5374b50be146d915f2af0bf2f0ee365b3f764cf329c84"),
    "reference.css": (469, "f8696458d7bd23009007647475c4ac1af43a3e9e799fd1e55f107eeb72d92649"),
}
PROVENANCE = {
    "provenance/source-identity.json": (57775, "6d95ddbaea3b0bd3351ff256f07cb35e3ec58aa5a1c867664caa44e2ed5fa9f5"),
    "provenance/package-lock.json": (20646, "c4d5346c98d370be970c7e494187eb4769e148cc57bb0636b5fccc68acbe6241"),
}


def digest(data):
    return sha256(data).hexdigest()


def safe_path(path):
    p = PurePosixPath(path)
    if not isinstance(path, str) or not path or "\\" in path or p.is_absolute() or any(x in ("", ".", "..") for x in path.split("/")):
        raise ValueError("unsafe member path")
    return path


class Reader:
    def __init__(self, root, mode):
        self.root = Path(root).resolve(strict=True)
        self.mode = mode
        self.members = {}
        self.head = None
        if mode == "worktree":
            base = self.root / PREFIX
            if not base.is_dir():
                raise ValueError("archive namespace absent from actual worktree")
            for p in [base, *base.rglob("*")]:
                if p.is_symlink() or p.is_junction() or not p.resolve().is_relative_to(self.root):
                    raise ValueError("linked archive member rejected")
                if p.is_file():
                    self.members[p.relative_to(base).as_posix()] = p
        else:
            overrides = ("GIT_DIR", "GIT_WORK_TREE", "GIT_COMMON_DIR", "GIT_INDEX_FILE", "GIT_OBJECT_DIRECTORY",
                         "GIT_ALTERNATE_OBJECT_DIRECTORIES", "GIT_NAMESPACE", "GIT_SHALLOW_FILE", "GIT_REPLACE_REF_BASE",
                         "GIT_CONFIG_PARAMETERS", "GIT_CONFIG_COUNT")
            if any(os.environ.get(name) for name in overrides):
                raise ValueError("Git storage overrides rejected; use the actual worktree/index/object store")
            toplevel = Path(self.git("rev-parse", "--show-toplevel").decode().strip()).resolve()
            if toplevel != self.root:
                raise ValueError("--root must be the actual Git worktree root")
            self.head = self.git("rev-parse", "--verify", "HEAD^{commit}").decode().strip()
            if mode == "index":
                listing = self.git("ls-files", "--stage", "-z", "--", PREFIX)
            else:
                listing = self.git("ls-tree", "-r", "-z", self.head, "--", PREFIX)
            for item in listing.split(b"\0"):
                if not item:
                    continue
                meta, path = item.split(b"\t", 1)
                parts = meta.decode("ascii").split()
                full = path.decode("utf-8")
                if not full.startswith(PREFIX + "/"):
                    raise ValueError("Git path escaped archive prefix")
                rel = safe_path(full[len(PREFIX) + 1:])
                if parts[0] not in ("100644", "100755"):
                    raise ValueError("non-regular Git member rejected")
                if mode == "index" and parts[2] != "0":
                    raise ValueError("unmerged index entry rejected")
                if mode == "head" and parts[1] != "blob":
                    raise ValueError("non-blob HEAD member rejected")
                oid = parts[1] if mode == "index" else parts[2]
                if rel in self.members:
                    raise ValueError("duplicate Git member rejected")
                self.members[rel] = oid
            if not self.members:
                raise ValueError("archive namespace absent from actual " + mode)

    def git(self, *args):
        result = subprocess.run(["git", "--no-replace-objects", "--no-optional-locks", "-C", str(self.root), *args],
                                stdout=subprocess.PIPE, stderr=subprocess.PIPE, check=False, timeout=60)
        if result.returncode:
            raise ValueError("actual read-only Git command failed: " + result.stderr.decode("utf-8", "replace").strip())
        return result.stdout

    def read(self, path):
        value = self.members[safe_path(path)]
        return value.read_bytes() if self.mode == "worktree" else self.git("cat-file", "blob", value)


def decode_png(data):
    """Validate every chunk CRC and reverse PNG row filters, without Pillow."""
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        raise ValueError("PNG signature")
    offset, header, packed, ended, chunks = 8, None, bytearray(), False, []
    while offset < len(data):
        if offset + 12 > len(data):
            raise ValueError("PNG truncated chunk")
        length = struct.unpack(">I", data[offset:offset + 4])[0]
        typ = data[offset + 4:offset + 8]
        end = offset + 12 + length
        if end > len(data):
            raise ValueError("PNG truncated payload")
        payload = data[offset + 8:offset + 8 + length]
        crc = struct.unpack(">I", data[offset + 8 + length:end])[0]
        if zlib.crc32(typ + payload) & 0xffffffff != crc:
            raise ValueError("PNG CRC mismatch in " + typ.decode("ascii", "replace"))
        chunks.append(typ)
        if typ == b"IHDR":
            if header is not None or len(chunks) != 1 or length != 13:
                raise ValueError("PNG invalid IHDR")
            header = struct.unpack(">IIBBBBB", payload)
        elif typ == b"IDAT":
            if header is None:
                raise ValueError("PNG IDAT before IHDR")
            packed.extend(payload)
        elif typ == b"IEND":
            if length or end != len(data):
                raise ValueError("PNG invalid IEND or trailing bytes")
            ended = True
        elif typ[0] & 32 == 0:
            raise ValueError("PNG unsupported critical chunk")
        offset = end
    if header is None or not ended or not packed:
        raise ValueError("PNG incomplete")
    width, height, depth, color, compression, filtering, interlace = header
    if not (0 < width <= 4096 and 0 < height <= 4096 and depth == 8 and color in (2, 6)
            and compression == filtering == interlace == 0):
        raise ValueError("PNG unsupported dimensions or encoding")
    bpp = 4 if color == 6 else 3
    stride = width * bpp
    inflater = zlib.decompressobj()
    raw = inflater.decompress(bytes(packed), height * (stride + 1) + 1)
    if len(raw) != height * (stride + 1) or not inflater.eof or inflater.unused_data or inflater.unconsumed_tail:
        raise ValueError("PNG incorrect decompressed length or stream")
    decoded = bytearray()
    previous = bytearray(stride)
    for rownum in range(height):
        start = rownum * (stride + 1)
        filt = raw[start]
        if filt > 4:
            raise ValueError("PNG unknown row filter")
        row = bytearray(raw[start + 1:start + 1 + stride])
        for index in range(stride):
            left = row[index - bpp] if index >= bpp else 0
            up = previous[index]
            upper_left = previous[index - bpp] if index >= bpp else 0
            if filt == 0:
                prediction = 0
            elif filt == 1:
                prediction = left
            elif filt == 2:
                prediction = up
            elif filt == 3:
                prediction = (left + up) // 2
            else:
                value = left + up - upper_left
                distances = (abs(value - left), abs(value - up), abs(value - upper_left))
                prediction = (left, up, upper_left)[distances.index(min(distances))]
            row[index] = (row[index] + prediction) & 255
        decoded.extend(row)
        previous = row
    if color == 2:
        rgba = bytearray()
        for index in range(0, len(decoded), 3):
            rgba.extend(decoded[index:index + 3])
            rgba.append(255)
        decoded = rgba
    return width, height, bytes(decoded)


class Audit:
    def __init__(self, reader, seal_sha):
        self.reader, self.seal_sha = reader, seal_sha
        self.errors, self.captures, self.commands = [], [], []

    def require(self, condition, code, detail):
        if not condition:
            self.errors.append({"code": code, "detail": detail})
        return bool(condition)

    def stage(self, name, function):
        try:
            function()
        except (ValueError, KeyError, TypeError, UnicodeError, struct.error, zlib.error, OSError) as error:
            self.errors.append({"code": name, "detail": str(error)})

    def raw(self, path):
        return self.reader.read("run-001/" + safe_path(path))

    def obj(self, path):
        return json.loads(self.raw(path))

    def check_manifest(self, manifest, actual, prefix, count, label):
        files = manifest["files"]
        paths = [safe_path(row["path"]) for row in files]
        self.require(manifest["artifact_count"] == len(files) == count, label + "-count", "manifest count must equal actual enumerated expected members")
        self.require(len(paths) == len(set(paths)), label + "-duplicates", "manifest paths must be unique")
        expected = set(paths)
        self.require(expected == actual, label + "-membership", "missing=" + repr(sorted(expected - actual)) + "; extra=" + repr(sorted(actual - expected)))
        for row in files:
            path = prefix + row["path"]
            if path not in self.reader.members:
                continue
            data = self.reader.read(path)
            self.require(len(data) == row["bytes"] and digest(data) == row["sha256"], label + "-bytes", path)

    def manifests(self):
        raw = self.reader.read("archive-seal.json")
        self.require(digest(raw) == self.seal_sha, "seal-pin", "external seal SHA256 differs from independently supplied pin")
        seal = json.loads(raw)
        self.require(seal["source_manifest_sha256"] == SOURCE_MANIFEST_SHA256, "seal-source-pin", "source pin")
        self.check_manifest(seal, set(self.reader.members) - {"archive-seal.json"}, "", SEAL_MEMBER_COUNT, "seal")
        original = self.raw("artifact-manifest.json")
        self.require(digest(original) == SOURCE_MANIFEST_SHA256, "source-manifest-pin", "original frozen source manifest changed")
        source = json.loads(original)
        self.require(source["schema"] == 1 and source["reference_cutoff"] == "2026-12-11"
                     and source["full_functionality_or_performance_acceptance"] is False, "source-scope", "source schema/cutoff/limited acceptance")
        actual = {p[len("run-001/"):] for p in self.reader.members if p.startswith("run-001/")} - {"artifact-manifest.json"}
        self.check_manifest(source, actual, "run-001/", SOURCE_ARTIFACT_COUNT, "source")

    def assets(self):
        for path, (length, checksum) in PROVENANCE.items():
            data = self.reader.read(path)
            self.require(len(data) == length and digest(data) == checksum, "provenance-bytes", path)
        source = json.loads(self.reader.read("provenance/source-identity.json"))
        lock = json.loads(self.reader.read("provenance/package-lock.json"))
        self.require(source["source_package"] == "naive-ui@2.45.3" and source["vue"] == "3.5.34" and source["cli"] == "0.1.26"
                     and lock["packages"]["node_modules/naive-ui"]["version"] == "2.45.3"
                     and lock["packages"]["node_modules/vue"]["version"] == "3.5.34", "provenance-versions", "frozen source identity and lock versions")
        identity = self.obj("asset-identity.json")
        self.require(identity["official_assets_unmodified"] is True and identity["harness_only_added_debug_and_cross_props"] is True
                     and identity["reference_cutoff"] == "2026-12-11" and identity["apex_or_native_or_performance_acceptance"] is False,
                     "asset-scope", "original assets and harness scope")
        rows = {x["destination"]: x for x in identity["assets"]}
        self.require(set(rows) == set(SOURCE_ASSETS), "asset-membership", "four source asset identities")
        for path, (length, checksum) in SOURCE_ASSETS.items():
            data, row = self.raw(path), rows[path]
            self.require(len(data) == length == row["bytes"] and digest(data) == checksum == row["sha256"] and row["raw_unchanged"] is True,
                         "runtime-asset-bytes" if path.startswith("vendor/") else "original-harness-bytes", path)

    def capture(self, index, case):
        name = case["name"]
        actual = self.obj("captures/" + name + ".json")
        tile = actual["tile"]
        png = self.raw("captures/" + name + ".tile.png")
        rgba = self.raw("captures/" + name + ".tile.rgba")
        width, height, decoded = decode_png(png)
        frame_width, frame_height, frame_rgba = decode_png(self.raw("captures/" + name + ".frame.png"))
        urls = re.findall(r"data:image/png;base64,[A-Za-z0-9+/=]+", actual["mounted"]["backgroundImage"])
        urls_inline = re.findall(r"data:image/png;base64,[A-Za-z0-9+/=]+", actual["mounted"]["inlineStyle"])
        dataurl = tile["dataURL"]
        self.require(dataurl.startswith("data:image/png;base64,") and base64.b64decode(dataurl.split(",", 1)[1], validate=True) == png
                     and urls == urls_inline == [dataurl] * (2 if case["cross"] else 1), "png-data-url", name)
        self.require((width, height) == (48, 48) and tile["width"] == tile["height"] == 48 and tile["bytes"] == len(rgba) == 9216
                     and decoded == rgba == base64.b64decode(tile["rgbaBase64"], validate=True), "png-rgba-exact", name)
        histogram = [Counter(rgba[3::4])[n] for n in range(256)]
        nonzero = sum(histogram[1:])
        maximum = max((n for n, count in enumerate(histogram) if count), default=-1)
        self.require(tile["alphaHistogram"] == histogram and tile["nonzeroAlpha"] == nonzero and tile["maxAlpha"] == maximum,
                     "capture-recomputed-alpha", name)
        self.require((frame_width, frame_height) == (480, 288) and len(frame_rgba) == 480 * 288 * 4, "frame-png", name)
        self.require(actual["case"] == case and actual["changed"] == index + 1 and actual["clicks"] == 0 and actual["errors"] == []
                     and actual["deviceScale"] == 1.5 and actual["browser"]["platform"] == "Win32"
                     and "Windows NT 10.0" in actual["browser"]["userAgent"] and "Edg/158.0.0.0" in actual["browser"]["userAgent"], "capture-context", name)
        self.require(actual["authority"] == "actual frozen Naive mounted component and browser-decoded PNG"
                     and actual["package"] == "naive-ui@2.45.3 frozen dist/index.prod.js NWatermark + vue@3.5.34", "capture-authority", name)
        props = {"content": case["text"], "rotate": case["angle"], "debug": True, "cross": case["cross"],
                 "fontColor": "rgba(128,128,128," + str(case["opacity"]) + ")", "width": 32, "height": 32,
                 "xGap": 0, "yGap": 0, "xOffset": 0, "yOffset": 0, "fontSize": 14, "lineHeight": 14,
                 "fontWeight": 400, "fontFamily": "Arial", "style": {"width": "320px", "height": "192px"}}
        self.require(actual["props"] == props, "capture-props", name)
        mounted = actual["mounted"]
        size, position = ("32px auto, 32px auto", "16px 16px, 0px 0px") if case["cross"] else ("32px auto", "0% 0%")
        self.require(mounted["bounds"] == [8, 8, 320, 192] and mounted["backgroundSize"] == size
                     and mounted["backgroundPosition"] == position and mounted["backgroundRepeat"] == ("repeat, repeat" if case["cross"] else "repeat")
                     and mounted["pointerEvents"] == "none" and mounted["transform"] == "none" and mounted["zIndex"] == "10"
                     and mounted["containerClass"] == "n-watermark-container n-watermark-container--selectable", "mounted-style", name)
        self.require(actual["font"]["familyRequested"] == "Arial" and actual["font"]["readyStatus"] == "loaded"
                     and actual["font"]["check14"] is True, "font-record", name)
        self.captures.append({"case": name, "tile_size": [width, height], "nonzero_alpha": nonzero,
                              "max_alpha": maximum, "background_size": size, "background_position": position,
                              "png_sha256": digest(png), "rgba_sha256": digest(rgba)})

    def capture_all(self):
        cases = self.obj("cases.json")
        if not self.require([x["name"] for x in cases] == list(CASE_NAMES), "case-membership", "eight ordered frozen cases"):
            return
        expected_text = ("", "", "", "", "A", "A", "\n", "")
        expected_angle = (0, 90, 45, -90, 0, 90, 0, 90)
        for index, case in enumerate(cases):
            self.require(case == {"name": CASE_NAMES[index], "text": expected_text[index], "angle": expected_angle[index],
                                  "opacity": 0 if index in (4, 5, 6) else 0.3, "tile": [32, 32], "gap": [0, 0],
                                  "offset": [0, 0], "fontSize": 14, "lineHeight": 14, "fontWeight": 400,
                                  "fontFamily": "Arial", "debug": True, "cross": index == 7}, "case-props", case["name"])
            self.stage("capture-" + case["name"], lambda i=index, c=case: self.capture(i, c))
        config = self.obj("config.json")
        self.require(config == {"browser": {"browserName": "chromium", "launchOptions": {"channel": "msedge", "headless": True},
                                            "contextOptions": {"viewport": {"width": 560, "height": 360}, "deviceScaleFactor": 1.5}},
                                "outputDir": ORIGINAL_ROOT + "\\captures"}, "viewport-config", "frozen Edge viewport 560x360 DPR1.5")
        rows = {x["case"]: x for x in self.captures}
        expected = ((0, 0), (188, 127), (122, 127), (188, 127), (188, 191), (188, 191), (188, 191), (188, 127))
        self.require(len(rows) == 8 and all((rows[n]["nonzero_alpha"], rows[n]["max_alpha"]) == expected[i] for i, n in enumerate(CASE_NAMES)),
                     "reference-observations", "computed alpha observations")
        if len(rows) == 8:
            self.require(rows["empty-ninety"]["rgba_sha256"] == rows["empty-negative-ninety"]["rgba_sha256"] == rows["cross-empty-ninety"]["rgba_sha256"]
                         and rows["alpha-zero"]["rgba_sha256"] == rows["newline-zero"]["rgba_sha256"], "reference-equalities", "computed debug tile equalities")

    def command_all(self):
        expected = [("001-open", ["open", "http://127.0.0.1:18774", "--config=" + ORIGINAL_ROOT + "\\config.json"]),
                    ("002-initial-snapshot", ["snapshot"]), ("003-trace-start", ["tracing-start"])]
        for index, name in enumerate(CASE_NAMES):
            seq = 4 + index * 4
            expected.extend([(f"{seq:03}-select-{name}", ["click", "e" + str(index + 7)]),
                             (f"{seq+1:03}-snapshot-{name}", ["snapshot"]),
                             (f"{seq+2:03}-capture-{name}", ["--raw", "eval", "() => window.reference.capture()"]),
                             (f"{seq+3:03}-screenshot-{name}", ["screenshot", "e3", "--filename=" + name + ".frame.png", "--hires"])])
        expected.extend([("036-trace-stop", ["tracing-stop"]), ("037-close", ["close"])])
        for directory, args in expected:
            record = self.obj("checks/" + directory + "/result.json")
            stdout, stderr = self.raw("checks/" + directory + "/stdout.raw"), self.raw("checks/" + directory + "/stderr.raw")
            self.require(record["command"] == [*CLI, "-s=" + SESSION, *args] and record["cwd"] == ORIGINAL_ROOT + "\\captures",
                         "cli-exact-command", directory)
            self.require(record["exit_code"] == 0, "cli-exit-code", directory)
            self.require(record["stdout_sha256"] == digest(stdout) and record["stderr_sha256"] == digest(stderr), "cli-raw-digest", directory)
            self.require(datetime.fromisoformat(record["started_utc"]) <= datetime.fromisoformat(record["finished_utc"]), "cli-timestamps", directory)
            if "-capture-" in directory:
                name = directory.split("-capture-", 1)[1]
                self.require(json.loads(stdout) == self.obj("captures/" + name + ".json"), "cli-capture-raw", name)
            self.commands.append(record)
        self.require(len(self.commands) == 37, "cli-recomputed-count", "37 original command records")
        self.require(b"opened with pid 48388" in self.raw("checks/001-open/stdout.raw")
                     and self.raw("checks/037-close/stdout.raw").strip() == ("Browser '" + SESSION + "' closed").encode(),
                     "browser-open-close", "owned session original open/close outputs")

    def cleanup(self):
        cleanup, server = self.obj("cleanup.json"), self.obj("server.stdout.raw")
        self.require(cleanup["command"] == ["C:/nodejs/node.exe", "D:\\apex\\target\\reference\\watermark-debug-browser-root\\server.mjs", ORIGINAL_ROOT, "18774"]
                     and cleanup["owned_popen_pid"] == server["pid"] == 47900 and server["ready"] is True
                     and server["port"] == 18774 and server["root"] == ORIGINAL_ROOT
                     and cleanup["exit_code"] == cleanup["poll_after_wait"] == 1 and cleanup["terminated_owned_child_only"] is True,
                     "cleanup-owned-popen", "recorded Popen-owned PID/command/exit must agree")
        for directory in ("final-checks", "final-checks-002"):
            for name, args in (("cli-version", ["--version"]), ("session-list", ["list", "--json"])):
                record = self.obj(directory + "/" + name + ".json")
                self.require(record["command"] == [*CLI, *args] and record["exit_code"] == 0
                             and self.raw(directory + "/" + name + ".stderr.raw") == b"", "final-cli-record", directory + "/" + name)
            self.require(self.raw(directory + "/cli-version.stdout.raw").strip() == b"0.1.26"
                         and json.loads(self.raw(directory + "/session-list.stdout.raw")) == {"browsers": []},
                         "recorded-session-absence", directory)
        port = self.obj("final-checks-002/port-confirmation.json")
        lines = self.raw("final-checks-002/port-matches.raw").splitlines()
        rows = [line.split() for line in lines if line.strip()]
        self.require(all(len(row) == 5 and row[0] == b"TCP" and row[1].rsplit(b":", 1)[-1] == b"18774" for row in rows),
                     "recorded-port-row-format", "filtered local port TCP rows")
        listeners = sum(len(row) == 5 and row[3] == b"LISTENING" for row in rows)
        self.require(port["command"] == ["netstat", "-ano", "-p", "TCP"] and port["exit_code"] == 0 and port["host"] == "127.0.0.1"
                     and port["port"] == 18774 and port["matched_local_port_rows"] == len(rows) == 0
                     and port["listening_rows"] == listeners == 0 and port["tcp_listening_absent"] is True,
                     "recorded-port-count", "recomputed filtered-row counts; full netstat stdout was not retained")
        failure = self.obj("preparation-failures/initial-failure.json")
        self.require(failure["actual_command"] == ["python", "-B", "target/reference/watermark-debug-browser-root/finalize.py"]
                     and failure["exit_code"] == 1 and failure["win32_socket_connect_ex_observed"] == 10035 and failure["asserted_expected"] == 10061
                     and failure["source_sha256"] == digest(self.raw("preparation-failures/finalizer-initial.py"))
                     == "8ebfe9fa1e3035b570f73823d47c578e65d470e18851975e709acc2baab4ccb1", "preserved-initial-failure", "10035 != 10061 remains an unaccepted first failure")

    def summaries(self):
        summary = self.obj("capture-results.json")
        self.require(summary["captures"] == self.captures and summary["commands"] == self.commands
                     and summary["complete"] is True and summary["official_assets_unmodified"] is True
                     and summary["apex_pixel_parity_tested"] is False and summary["native_physical_fps_acceptance"] is False,
                     "capture-summary-recomputed", "summary must agree with actual decoded captures and original CLI records")
        expected = {"actual_browser_cases": len(self.captures), "actual_cli_commands_successful": sum(x["exit_code"] == 0 for x in self.commands),
                    "official_assets_unmodified": True, "png_rgba_decode_exact_cases": len(self.captures),
                    "owned_server_exited_and_tcp_listener_absent": True, "owned_browser_session_absent": True,
                    "captures": [{**row, "original_png_rgba_equal_browser_decoded_rgba": True, "frame_physical_pixels": [480, 288]} for row in self.captures],
                    "apex_pixel_parity": "not_tested", "native_physical_fps_acceptance": "not_tested", "complete_goal_passes": "0/3"}
        self.require(self.obj("verification.json") == expected, "verification-recomputed", "verification counts/results must be recomputed from artifacts")

    def run(self):
        for name, function in (("manifests", self.manifests), ("assets", self.assets), ("captures", self.capture_all),
                               ("commands", self.command_all), ("cleanup", self.cleanup), ("summaries", self.summaries)):
            self.stage(name, function)
        return {"schema": 1, "mode": self.reader.mode, "actual_root": str(self.reader.root), "head_commit": self.reader.head,
                "archive_reference_pass": not self.errors, "formal_acceptance": "not_assigned", "whole_goal_passes": "0/3",
                "source_manifest_sha256": SOURCE_MANIFEST_SHA256, "external_seal_sha256": self.seal_sha,
                "enumerated_archive_members": len(self.reader.members), "recomputed_browser_cases": len(self.captures),
                "recomputed_original_cli_commands": len(self.commands), "captures": self.captures,
                "limits": ["Frozen Windows Edge reference only; no Apex pixel comparison, native, physical-display, or FPS acceptance.",
                           "No present-day process/socket/browser observation is performed.",
                           "Only filtered netstat rows were retained; full netstat stdout has a recorded digest but is unavailable for independent rescreening.",
                           "FontFaceSet.check does not identify the actual Canvas font file.",
                           "Initial socket 10035/10061 assertion failure and original source remain unaccepted and preserved."],
                "errors": self.errors}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", required=True, help="actual worktree root, or candidate root for worktree mode")
    parser.add_argument("--mode", choices=("worktree", "index", "head"), required=True)
    parser.add_argument("--seal-sha256", required=True, help="independently frozen archive-seal.json SHA256")
    args = parser.parse_args()
    if not re.fullmatch(r"[0-9a-f]{64}", args.seal_sha256):
        parser.error("--seal-sha256 must be lowercase SHA256")
    try:
        result = Audit(Reader(args.root, args.mode), args.seal_sha256).run()
    except (ValueError, KeyError, OSError, subprocess.SubprocessError) as error:
        result = {"schema": 1, "mode": args.mode, "archive_reference_pass": False, "formal_acceptance": "not_assigned",
                  "whole_goal_passes": "0/3", "errors": [{"code": "actual-storage-read", "detail": str(error)}]}
    print(json.dumps(result, ensure_ascii=False, indent=2))
    return 0 if result["archive_reference_pass"] else 1


if __name__ == "__main__":
    sys.exit(main())
