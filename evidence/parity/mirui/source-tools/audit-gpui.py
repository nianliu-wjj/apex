"""Verify GPUI's complete pinned repository and its static API candidate inventory."""
import argparse
from collections import Counter
import csv
from hashlib import sha256
from io import BytesIO, StringIO
from pathlib import Path, PurePosixPath
import re
import stat
import tomllib
from zipfile import ZipFile

COMMIT = "531fd5df2f7fb9c6f8406f885c5254dfa5755ba9"
ARCHIVE_SIZE = 7_708_995
ARCHIVE_SHA256 = "84dca92367c7bef061bcacbadde4f0488afc51e1fa1b39ea5dd7990b8da1c192"
FILE_COUNT = 533
ROOT = Path(__file__).resolve().parents[1]
EVIDENCE = ROOT / "evidence/parity/gpui"
SOURCE = ROOT / "target/reference/latest-2026-12-11/gpui-source" / f"gpui-{COMMIT}"
HEADER = ("path", "source_sha256", "line", "kind", "name", "visibility", "source")
PUBLIC = re.compile(r"\bpub\s*(\([^)]*\))?\s*(?:(?:async|unsafe|default)\s+|extern\s+)*"
                    r"(?:(extern\s+crate|fn|struct|enum|trait|type|union|const|static|mod|use)\b"
                    r"\s*([A-Za-z_][A-Za-z_0-9]*)?|([A-Za-z_][A-Za-z_0-9]*)\s*:)")
RESERVED = re.compile(r"(?:CON|PRN|AUX|NUL|COM[1-9]|LPT[1-9])(?:\..*)?\Z", re.I)
RAW_STRING = re.compile(r'(?:br|cr|r)(#*)"')
CHARACTER = re.compile(r"'(?:\\(?:u\{[0-9a-fA-F_]+\}|x[0-9a-fA-F]{2}|.)|[^'\\\n])'")


def relative_path(name):
    prefix = f"gpui-{COMMIT}/"
    if not name.startswith(prefix):
        raise ValueError(f"Unexpected ZIP root: {name!r}")
    path = name[len(prefix):].removesuffix("/")
    if not path:  # The ZIP's root directory.
        return None
    parts = path.split("/")
    if any(part in ("", ".", "..") or part.endswith((" ", "."))
           or re.search(r'[\x00-\x1f<>:"\\|?*]', part) or RESERVED.fullmatch(part)
           for part in parts) or PurePosixPath(path).is_absolute():
        raise ValueError(f"Unsafe portable ZIP path: {name!r}")
    return path


def mask_rust(source):
    """Blank comments and string/character literals while preserving offsets and lines."""
    result = list(source)
    index = 0
    while index < len(source):
        end = None
        if source.startswith("//", index):
            end = source.find("\n", index)
            if end == -1:
                end = len(source)
        elif source.startswith("/*", index):
            cursor, depth = index + 2, 1
            while cursor < len(source) and depth:
                if source.startswith("/*", cursor):
                    depth += 1
                    cursor += 2
                elif source.startswith("*/", cursor):
                    depth -= 1
                    cursor += 2
                else:
                    cursor += 1
            if depth:
                raise ValueError("Unterminated Rust block comment")
            end = cursor
        else:
            raw = RAW_STRING.match(source, index)
            if raw and (index == 0 or not (source[index - 1].isalnum() or source[index - 1] == "_")):
                closing = '"' + raw[1]
                end = source.find(closing, index + len(raw[0]))
                if end == -1:
                    raise ValueError("Unterminated Rust raw string")
                end += len(closing)
            elif source[index] == '"':
                cursor = index + 1
                while cursor < len(source):
                    if source[cursor] == "\\":
                        cursor += 2
                    elif source[cursor] == '"':
                        end = cursor + 1
                        break
                    else:
                        cursor += 1
                if end is None:
                    raise ValueError("Unterminated Rust string")
            elif source[index] == "'":
                # A short quoted character is different from a Rust lifetime.
                char = CHARACTER.match(source, index)
                if char:
                    end = index + len(char[0])
        if end is None:
            index += 1
        else:
            for cursor in range(index, end):
                if source[cursor] not in "\r\n":
                    result[cursor] = " "
            index = end
    return "".join(result)


def compact(source):
    return " ".join(source.split())


def rust_candidates(source):
    masked = mask_rust(source)
    rows = []
    public_traits = []
    for match in PUBLIC.finditer(masked):
        visibility = "restricted" if match[1] else "public"
        kind, name = (match[2], match[3]) if match[2] else ("field", match[4])
        finish = re.search(r"[;{\n]", masked[match.end():])
        end = match.end() + (finish.start() if finish else 0)
        snippet = compact(source[match.start():end])
        rows.append((match.start(), kind, name or "<reexport>", visibility, snippet))
        if kind == "trait" and visibility == "public":
            start = masked.find("{", match.end())
            if start != -1:
                depth, cursor = 1, start + 1
                while cursor < len(masked) and depth:
                    depth += (masked[cursor] == "{") - (masked[cursor] == "}")
                    cursor += 1
                if depth == 0:
                    public_traits.append((start + 1, cursor - 1))
    for start, end in public_traits:
        depth = 0
        for match in re.finditer(r"[{}]|\b(?:async\s+|unsafe\s+)?(fn|type|const)\s+([A-Za-z_][A-Za-z_0-9]*)", masked[start:end]):
            if match[0] == "{":
                depth += 1
            elif match[0] == "}":
                depth -= 1
            elif depth == 0:
                offset = start + match.start()
                line_end = source.find("\n", offset)
                rows.append((offset, f"trait-{match[1]}", match[2], "implicit-public-trait",
                             compact(source[offset:line_end if line_end != -1 else len(source)])))
    # shortcut: these are lexical review sites, not expanded macros or compiler-resolved API reachability.
    for match in re.finditer(r"\bmacro_rules!\s*([A-Za-z_][A-Za-z_0-9]*)|"
                            r"#\[(cfg|cfg_attr|macro_export|proc_macro(?:_attribute|_derive)?)\b", masked):
        offset = match.start()
        line_end = source.find("\n", offset)
        rows.append((offset, "macro-definition" if match[1] else "attribute-source",
                     match[1] or match[2], "review", compact(source[offset:line_end if line_end != -1 else len(source)])))
    for match in re.finditer(r"\b(include(?:_str|_bytes)?|[A-Za-z_][A-Za-z_0-9]*style[A-Za-z_0-9]*)!", masked):
        rows.append((match.start(), "generation-source", match[1], "review",
                     compact(source[match.start():source.find("\n", match.start()) if "\n" in source[match.start():] else len(source)])))
    return [(source.count("\n", 0, offset) + 1, kind, name, visibility, snippet)
            for offset, kind, name, visibility, snippet in sorted(set(rows))]


def build(archive):
    files, seen = {}, set()
    total = 0
    for entry in archive.infolist():
        path = relative_path(entry.filename)
        if path is None:
            if not entry.is_dir():
                raise ValueError("Archive root must be a directory")
            continue
        if path.casefold() in seen:
            raise ValueError(f"Duplicate or case-colliding ZIP path: {path}")
        seen.add(path.casefold())
        mode = entry.external_attr >> 16
        if stat.S_IFMT(mode) not in (0, stat.S_IFREG, stat.S_IFDIR, stat.S_IFLNK):
            raise ValueError(f"Unsupported ZIP entry type: {path}")
        total += entry.file_size
        if total > 64 * 1024 * 1024 or entry.file_size > 32 * 1024 * 1024:
            raise ValueError("ZIP exceeded uncompressed source bounds")
        if not entry.is_dir():
            files[path] = archive.read(entry)
    if len(files) != FILE_COUNT:
        raise ValueError(f"Expected {FILE_COUNT} complete-repository files, found {len(files)}")
    metadata = tomllib.loads(files["crates/gpui/Cargo.toml"].decode("utf-8"))
    if metadata["package"]["version"] != "0.3.0":
        raise ValueError("GPUI package version does not match the stable freeze")
    if len(tomllib.loads(files["Cargo.toml"].decode("utf-8"))["workspace"]["members"]) != 19:
        raise ValueError("GPUI workspace member inventory differs from the pinned source")
    manifest = "".join(f"{sha256(data).hexdigest()}  {path}\n" for path, data in sorted(files.items()))
    output = StringIO(newline="")
    writer = csv.writer(output, delimiter="\t", lineterminator="\n")
    writer.writerow(HEADER)
    counts = Counter()
    for path, data in sorted(files.items()):
        digest = sha256(data).hexdigest()
        if path.endswith(".rs"):
            for line, kind, name, visibility, snippet in rust_candidates(data.decode("utf-8")):
                writer.writerow((path, digest, line, kind, name, visibility, snippet))
                counts[kind] += 1
        elif path.endswith("Cargo.toml"):
            metadata = tomllib.loads(data.decode("utf-8"))
            for feature, dependencies in sorted(metadata.get("features", {}).items()):
                # The table source is authoritative; the line is a navigation hint.
                line = next((number for number, text in enumerate(data.decode("utf-8").splitlines(), 1)
                             if re.match(rf"\s*{re.escape(feature)}\s*=", text)), 1)
                writer.writerow((path, digest, line, "cargo-feature", feature, "review", repr(dependencies)))
                counts["cargo-feature"] += 1
    return files, manifest.encode("utf-8"), output.getvalue().encode("utf-8"), counts


def self_check():
    assert relative_path(f"gpui-{COMMIT}/crates/gpui/src/gpui.rs") == "crates/gpui/src/gpui.rs"
    for invalid in ("../outside.rs", "C:/outside", "a\\b", "CON.rs", "a/../b", "a//b", "a/b."):
        try:
            relative_path(f"gpui-{COMMIT}/{invalid}")
        except ValueError:
            continue
        raise AssertionError(f"Accepted unsafe path {invalid!r}")
    source = '/* pub fn fake() {} /* nested */ */\nconst S: &str = r#"pub fn raw() {}"#;\npub trait T { fn run(&self); fn default(&self) { fn private() {} } }\npub(crate) struct Hidden;\npub fn real(x: &\'static str) { let c = \'\\u{7b}\'; }\n'
    rows = rust_candidates(source)
    names = {row[2] for row in rows}
    assert names == {"T", "run", "default", "Hidden", "real"}, names
    assert next(row for row in rows if row[2] == "Hidden")[3] == "restricted"
    assert len(mask_rust(source)) == len(source)
    assert mask_rust(source).count("\n") == source.count("\n")
    assert SOURCE.resolve().is_relative_to((ROOT / "target/reference/latest-2026-12-11/gpui-source").resolve())
    assert EVIDENCE.resolve().is_relative_to((ROOT / "evidence/parity").resolve())


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    parser.add_argument("--write", action="store_true", help="write the two reproducible evidence inventories")
    parser.add_argument("--extract", action="store_true", help="materialize verified source below the fixed target directory")
    args = parser.parse_args()
    self_check()
    with args.archive.open("rb") as archive_file:
        data = archive_file.read(ARCHIVE_SIZE + 1)
    if len(data) != ARCHIVE_SIZE or sha256(data).hexdigest() != ARCHIVE_SHA256:
        raise ValueError("ZIP identity differs from the frozen official GPUI repository")
    with ZipFile(BytesIO(data)) as archive:
        files, manifest, candidates, counts = build(archive)
    for name, content in (("source-manifest.sha256", manifest), ("public-api-candidates.tsv", candidates)):
        destination = (EVIDENCE / name).resolve()
        if not destination.is_relative_to(EVIDENCE.resolve()):
            raise ValueError("Evidence path escapes the fixed output directory")
        if args.write:
            destination.parent.mkdir(parents=True, exist_ok=True)
            destination.write_bytes(content)
        elif destination.read_bytes().replace(b"\r\n", b"\n") != content:
            raise ValueError(f"Inventory differs from pinned ZIP: {destination}")
    if args.extract:
        for path, content in sorted(files.items()):
            destination = (SOURCE / path).resolve()
            if not destination.is_relative_to(SOURCE.resolve()):
                raise ValueError(f"Extraction escapes the fixed source directory: {path}")
            if destination.exists():
                if not destination.is_file() or destination.read_bytes() != content:
                    raise ValueError(f"Existing source differs; refusing overwrite: {path}")
            else:
                destination.parent.mkdir(parents=True, exist_ok=True)
                # ZIP symlinks are stored as plain target-text files; never follow upstream links.
                destination.write_bytes(content)
    print(f"GPUI {COMMIT}: {len(files)} files, {sum(path.endswith('.rs') for path in files)} Rust files, "
          f"{sum(map(len, files.values()))} source bytes; {sum(counts.values())} lexical candidates.")
    print(f"Candidate kinds: {dict(sorted(counts.items()))}. Not a parity result.")


if __name__ == "__main__":
    main()
