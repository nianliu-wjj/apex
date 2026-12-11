"""Prepare egui fixed-repository acquisition; library crate identity remains separate."""
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
OUT = ROOT / "target/reference/egui-inventory-proposed"
assert Path(__file__).resolve() == OUT / "prepare-acquisition.py"
source = (ROOT / "target/reference/viva-inventory-proposed/acquire-viva.py").read_text()
for old, new in [("Viva", "egui"), ("viva", "egui"), ("eguiui/egui", "emilk/egui"),
    ("0.6.12", "0.38.0"), ("v0.38.0", "0.38.0"), ("92ab4d138411f2c306450e58c820b96bfad12473", "41b4e10d14ab9f0ca6cf19c0074a9c1f13813f9e")]:
    source = source.replace(old, new)
start = source.index('for source in record["sources"]:')
end = source.index('if sys.argv[1:] == ["archive"]:')
common = '''def put_immutable(name, data):
    destination = OUT / name
    assert not destination.is_symlink()
    if destination.exists():
        assert destination.read_bytes() == data, "do not refresh frozen metadata"
    else:
        destination.write_bytes(data)


names = {"crate_versions": "frozen-crates-io.raw.json", "github_latest_release": "frozen-release.raw.json", "git_tags": "frozen-git-tags.raw.txt"}
for source in record["sources"]:
    data = (ROOT / source["observed_file"]).read_bytes()
    assert len(data) == source["bytes"] and sha256(data).hexdigest() == source["sha256"]
    destination = names[source["kind"]]
    put_immutable(destination, data)
    freeze["selected_release_raw_sources"].append({**source, "copied_as": destination})
put_immutable("frozen-version-identity.json", (json.dumps(freeze, indent=2) + "\\n").encode())
if sys.argv[1:] == ["freeze"]:
    print(json.dumps({"repository": record["repository"], "repository_tag_commit": COMMIT,
        "library_artifact_commit": record["library_artifact"]["source_commit"], "frozen_raw_count": len(names),
        "repository_and_crate_equivalence": "not_inferred"}, indent=2))
    sys.exit(0)
'''
source = source[:start] + common + source[end:]
destination = OUT / "acquire-egui.py"
assert not destination.exists()
destination.write_bytes(source.encode())
