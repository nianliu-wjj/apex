"""Verify CPUI's pinned complete repository; API rows are static review candidates."""
import argparse
from collections import Counter
import csv
from hashlib import sha256
import importlib.util
from io import BytesIO, StringIO
import json
from pathlib import Path
import re
import stat
import tomllib
from zipfile import ZipFile

COMMIT = "4715737c9184addf1b7f8532bb0166b3d21c8ff3"
ARCHIVE_SIZE = 3_207_117
ARCHIVE_SHA256 = "11e4f61685e19193a85016f39b9c6a73e646e8c8d25b7468e9e6e055b0a4bb29"
ROOT = Path(__file__).resolve().parents[1]
EVIDENCE = ROOT / "evidence/parity/cpui"
SOURCE = ROOT / "target/reference/latest-2026-12-11/cpui-source" / f"cpui-{COMMIT}"
MACRO_CALL = re.compile(r"\b([A-Za-z_][A-Za-z_0-9]*)!\s*[\[({]")
# Reuse the already checked Rust lexical scanner; do not duplicate a Rust parser here.
SCANNER_PATH = ROOT / "scripts/audit-gpui.py"
spec = importlib.util.spec_from_file_location("gpui_inventory_scanner", SCANNER_PATH)
scanner = importlib.util.module_from_spec(spec)
spec.loader.exec_module(scanner)


def safe_path(name):
    prefix = f"cpui-{COMMIT}/"
    if not name.startswith(prefix):
        raise ValueError(f"Unexpected CPUI archive root: {name!r}")
    path = name[len(prefix):].removesuffix("/")
    if not path:
        return None
    if any(part in ("", ".", "..") or part.endswith((" ", "."))
           or re.search(r'[\x00-\x1f<>:"\\|?*]', part) or scanner.RESERVED.fullmatch(part)
           for part in path.split("/")):
        raise ValueError(f"Unsafe CPUI archive path: {name!r}")
    return path


def inventories(archive):
    files, seen, links, total = {}, set(), [], 0
    for entry in archive.infolist():
        path = safe_path(entry.filename)
        if path is None:
            if not entry.is_dir():
                raise ValueError("The archive root is not a directory")
            continue
        if path.casefold() in seen:
            raise ValueError(f"Duplicate or case-colliding archive path: {path}")
        seen.add(path.casefold())
        mode = entry.external_attr >> 16
        if stat.S_IFMT(mode) not in (0, stat.S_IFREG, stat.S_IFDIR, stat.S_IFLNK):
            raise ValueError(f"Unsupported archive entry type: {path}")
        total += entry.file_size
        if total > 32 * 1024 * 1024 or entry.file_size > 16 * 1024 * 1024:
            raise ValueError("CPUI uncompressed archive exceeds its bounds")
        if not entry.is_dir():
            files[path] = archive.read(entry)
            if stat.S_ISLNK(mode):
                links.append(path)
    if len(files) != 451 or sum(path.endswith(".rs") for path in files) != 330:
        raise ValueError("Complete CPUI source file count differs from the frozen archive")
    root_manifest = tomllib.loads(files["Cargo.toml"].decode())
    if root_manifest["workspace"]["package"]["version"] != "0.2.1":
        raise ValueError("CPUI workspace version differs from the stable freeze")
    if tomllib.loads(files["crates/cpui/Cargo.toml"].decode())["package"]["name"] != "cpui":
        raise ValueError("CPUI package identity differs from the freeze")
    manifest = "".join(f"{sha256(data).hexdigest()}  {path}\n" for path, data in sorted(files.items())).encode()
    output = StringIO(newline="")
    writer = csv.writer(output, delimiter="\t", lineterminator="\n")
    writer.writerow(scanner.HEADER)
    counts, packages = Counter(), []
    for path, data in sorted(files.items()):
        digest = sha256(data).hexdigest()
        if path.endswith(".rs"):
            source = data.decode("utf-8")
            rows = scanner.rust_candidates(source)
            # All invocation sites remain review candidates, including private and test macros.
            for match in MACRO_CALL.finditer(scanner.mask_rust(source)):
                line = source.count("\n", 0, match.start()) + 1
                rows.append((line, "macro-call-source", match[1], "review", source.splitlines()[line - 1].strip()))
            for line, kind, name, visibility, snippet in sorted(set(rows)):
                writer.writerow((path, digest, line, kind, name, visibility, snippet))
                counts[kind] += 1
        elif path.endswith("Cargo.toml"):
            metadata = tomllib.loads(data.decode("utf-8"))
            if "package" in metadata:
                packages.append({"manifest": path, "name": metadata["package"]["name"],
                                 "features": metadata.get("features", {}),
                                 "target_tables": sorted(metadata.get("target", {}))})
            for feature, dependencies in sorted(metadata.get("features", {}).items()):
                line = next((number for number, text in enumerate(data.decode().splitlines(), 1)
                             if re.match(rf"\s*{re.escape(feature)}\s*=", text)), 1)
                writer.writerow((path, digest, line, "cargo-feature", feature, "review", repr(dependencies)))
                counts["cargo-feature"] += 1
    candidates = output.getvalue().encode()
    metadata = {"version": "0.2.1", "commit": COMMIT, "archive_bytes": ARCHIVE_SIZE,
                "archive_sha256": ARCHIVE_SHA256, "file_count": len(files), "rust_file_count": 330,
                "source_bytes": total, "symlink_paths": links,
                "manifest_sha256": sha256(manifest).hexdigest(),
                "candidate_sha256": sha256(candidates).hexdigest(), "candidate_counts": dict(sorted(counts.items())),
                "scanner": {"path": "scripts/audit-gpui.py", "sha256": sha256(SCANNER_PATH.read_bytes()).hexdigest()},
                "workspace_members": root_manifest["workspace"]["members"], "cargo_packages": packages,
                "api_reachability": "not_compiler_resolved", "feature_coverage": "not_verified",
                "complete_reinspection_success_streak": 0}
    return files, {"source-manifest.sha256": manifest, "public-api-candidates.tsv": candidates,
                   "inventory.json": (json.dumps(metadata, ensure_ascii=False, indent=2) + "\n").encode()}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    parser.add_argument("--write", action="store_true")
    parser.add_argument("--extract", action="store_true")
    args = parser.parse_args()
    scanner.self_check()
    assert [match[1] for match in MACRO_CALL.finditer(scanner.mask_rust(
        'vec![1]; println!("quoted!{}"); /* hidden![] */'))] == ["vec", "println"]
    assert safe_path(f"cpui-{COMMIT}/crates/cpui/src/lib.rs") == "crates/cpui/src/lib.rs"
    for path in ("../escape", "/absolute", "a\\b", "CON.txt"):
        try:
            safe_path(f"cpui-{COMMIT}/{path}")
        except ValueError:
            continue
        raise AssertionError(f"Accepted unsafe path {path}")
    for output, parent in ((EVIDENCE, ROOT / "evidence/parity"),
                           (SOURCE, ROOT / "target/reference/latest-2026-12-11/cpui-source")):
        if not parent.resolve().is_relative_to(ROOT) or not output.resolve().is_relative_to(parent.resolve()):
            raise ValueError("Fixed CPUI output path escapes its intended directory")
    with args.archive.open("rb") as handle:
        data = handle.read(ARCHIVE_SIZE + 1)
    if len(data) != ARCHIVE_SIZE or sha256(data).hexdigest() != ARCHIVE_SHA256:
        raise ValueError("CPUI archive identity differs from the frozen official source")
    with ZipFile(BytesIO(data)) as archive:
        files, outputs = inventories(archive)
    for name, content in outputs.items():
        destination = EVIDENCE / name
        if args.write:
            EVIDENCE.mkdir(parents=True, exist_ok=True)
            destination.write_bytes(content)
        elif destination.read_bytes() != content:
            raise ValueError(f"CPUI inventory differs: {name}")
    if args.extract:
        for path, content in sorted(files.items()):
            destination = (SOURCE / path).resolve()
            if not destination.is_relative_to(SOURCE.resolve()):
                raise ValueError(f"Extraction path escapes the fixed CPUI directory: {path}")
            if destination.exists():
                if not destination.is_file() or destination.read_bytes() != content:
                    raise ValueError(f"Existing source differs; refusing overwrite: {path}")
            else:
                destination.parent.mkdir(parents=True, exist_ok=True)
                destination.write_bytes(content)  # Symlink target text is materialized as an inert file.
    print("CPUI complete repository: 451 files / 330 Rust files; inventories verified. Not a parity result.")


if __name__ == "__main__":
    main()
