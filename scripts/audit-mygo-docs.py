"""Index all committed English/Chinese MyGo contract pages without executing code.

Headings, original Markdown links and tables are navigation, never a functional
denominator. Default mode validates the immutable output offline; --write only
restores missing immutable formal output.
"""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import re

assert __debug__
ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "evidence/parity/mygo"
CACHE = ROOT / "target/reference/mygo-inventory-proposed"
assert Path(__file__).resolve() == ROOT / "scripts/audit-mygo-docs.py"
SOURCE = CACHE / "repository-source/mygo-a6b1443931c10e6308c5fec726ec9544ee54bba5"
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--write", action="store_true")
args = parser.parse_args()
manifest = {}
for line in (OUT / "source-manifest.sha256").read_text().splitlines():
    digest, relative = line.split("  ", 1)
    manifest[relative] = digest
pages = []
for relative in sorted(path for path in manifest if path.startswith(("docs/", "docs-zh/")) and path.endswith(".md")):
    raw = (SOURCE / relative).read_bytes()
    assert sha256(raw).hexdigest() == manifest[relative], relative
    lines = raw.decode("utf-8-sig").splitlines()
    headings, links, tables = [], [], []
    in_fence = False
    for n, line in enumerate(lines, 1):
        if re.match(r"^\s*(```|~~~)", line):
            in_fence = not in_fence
            continue
        if in_fence:
            continue
        if match := re.match(r"^(#{1,6})\s+(.+?)\s*#*\s*$", line):
            headings.append({"line": n, "level": len(match[1]), "title": match[2]})
        for match in re.finditer(r"\[([^\]]+)\]\(([^)]+)\)", line):
            links.append({"line": n, "label": match[1], "destination": match[2]})
        if line.lstrip().startswith("|"):
            tables.append({"line": n, "original_markdown": line})
    pages.append({"path": relative, "bytes": len(raw), "sha256": manifest[relative],
        "headings": headings, "links": links, "api_and_contract_table_rows": tables})
record = {"repository": "egoist/mygo", "version": "0.11.1", "commit": SOURCE.name.removeprefix("mygo-"),
    "source_manifest_sha256": sha256((OUT / "source-manifest.sha256").read_bytes()).hexdigest(),
    "scope": "every docs/*.md and docs-zh/*.md recursively from the fixed complete repository",
    "page_count": len(pages), "page_counts_by_root": {root: sum(row["path"].startswith(root + "/") for row in pages) for root in ("docs", "docs-zh")},
    "pages": pages, "limitations": "Original page headings/links/tables are source-contract navigation. No language parser or behavior evaluation; prose/code examples must still be reviewed. Counts are not functions or a denominator.",
    "function_denominator": "not_established", "full_parity": "not_verified", "upstream_executed": False}
data = (json.dumps(record, ensure_ascii=False, indent=2) + "\n").encode()
destination = OUT / "documentation-contract-index.json"
if args.write:
    if destination.exists():
        assert destination.read_bytes() == data, "do not refresh immutable formal index"
    else:
        destination.write_bytes(data)
assert destination.read_bytes() == data
print(json.dumps({key: record[key] for key in ("scope", "page_count", "page_counts_by_root", "function_denominator", "full_parity")}, indent=2))
