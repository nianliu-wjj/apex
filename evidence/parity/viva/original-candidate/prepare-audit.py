"""Prepare Viva-only static verifier from the existing safe whole-tree verifier."""
from pathlib import Path

root = Path(__file__).resolve().parents[3]
out = root / "target/reference/viva-inventory-proposed"
assert Path(__file__).resolve() == out / "prepare-audit.py"
source = (root / "target/reference/nsh-inventory-proposed/audit-nsh.py").read_text()
source = source[:source.index('manifest = "".join')]
for old, new in [
    ("NSH", "Viva"), ("nsh-inventory-proposed", "viva-inventory-proposed"),
    ("audit-nsh.py", "audit-viva.py"),
    ("24aaed6cad66d4456cbaae5145694dd9c1aafae0", "92ab4d138411f2c306450e58c820b96bfad12473"),
    ("8f8767c8e264361f276dce0026611173b047797c", "77ccbfbdab5453c9933a01751dd852966193a7c1"),
    ("29_146_580", "16_469_619"),
    ("5aca0e8e5c04e60955b9321de951fa7bf541b2b5b87b4a24ea156665e2a3b278", "6556f874d5317377de0a7397634c4b8bc544953012f9b88d6533908c3511c18a"),
    ("410ff1e050847de42cca8ee4fc8b80a5c9a9dbfee907b0880d7ce6ab4e8fb093", "b4c9c56443443dac18911463f944877e2cef7f2d291dedc3acdbc8f65c125f98"),
    ("46acc2c4a9b27738765d76aacc8fa28dc4e03721498c4558670b6537ed7b13ea", "5146cde9921699953bbceac454a90f7a8c2c191e818bad10b5817afa774cfb1f"),
    ('PREFIX = f"nsh-{COMMIT}"', 'PREFIX = f"viva-{COMMIT}"'),
    ("len(commit) == 534", "len(commit) == 531"),
    ("len(bundle) == 200_393", "len(bundle) == 173_424"),
    ("len(trees) == 495", "len(trees) == 277"),
    ("len(listing) == 369_454", "len(listing) == 284_813"),
    ("1d5afbf6f0ceb9fb445503b8f9d471467580cf349106cd6eda1e4bcc13e69fd9", "630d0cf82a5eb0da3073a164f2b65161d1bc3fa34f54da28bc818c15c40f779f"),
    ("len(files) == 3894", "len(files) == 3320"),
    ("total == 81_504_474", "total == 37_177_923"),
    ('assert sum(path.endswith(".rs") for path in files) == 1626', 'assert sum(path.endswith(".go") for path in files) == 2784'),
    ('assert sum(path.endswith((".ts", ".tsx")) for path in files) == 1177', 'assert sum(path.endswith((".ts", ".tsx")) for path in files) == 26'),
    ('        destination.write_bytes(data)\n', '        if destination.exists():\n            assert destination.read_bytes() == data, f"do not refresh existing inventory: {name}"\n        else:\n            destination.write_bytes(data)\n'),
    ('def mask_other(text):', 'def mask_other(text, go=False):'),
    ('if text[finish] == "\\\\":', 'if text[finish] == "\\\\" and not (go and quote == "`"):'),
]:
    assert old in source, old
    source = source.replace(old, new)
addition = (out / "audit-body.fragment.txt").read_text()
destination = out / "audit-viva.py"
assert not destination.exists()
destination.write_bytes((source + addition).encode())
