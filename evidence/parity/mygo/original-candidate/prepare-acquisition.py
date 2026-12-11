"""Prepare fixed MyGo official acquisition using validated metadata, never guessed descriptors."""
import ast
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
OUT = ROOT / "target/reference/mygo-inventory-proposed"
source = (ROOT / "target/reference/egui-inventory-proposed/acquire-egui.py").read_text(encoding="utf-8")
source = source.replace("egui", "mygo").replace("emilk/mygo", "egoist/mygo")
source = source.replace('assert record["version"] == "0.38.0" and record["source_commit"] == "41b4e10d14ab9f0ca6cf19c0074a9c1f13813f9e"',
    'assert record["version"] == "0.11.1" and record["tag"] == "v0.11.1" and record["source_commit"] == "a6b1443931c10e6308c5fec726ec9544ee54bba5"\nassert record["selected_release"]["id"] == 465775667 and record["selected_release"]["tag_name"] == record["tag"]\nassert record["selected_release"]["draft"] is False and record["selected_release"]["prerelease"] is False\nREPOSITORY = record["repository"].removeprefix("https://github.com/")\nassert REPOSITORY == "egoist/mygo"')
source = source.replace('names = {"crate_versions": "frozen-crates-io.raw.json", "github_latest_release": "frozen-release.raw.json", "git_tags": "frozen-git-tags.raw.txt"}',
    'names = {"github_release": "frozen-stable-release.raw.json", "git_refs": "frozen-git-refs.raw.txt", "github_latest_release": "frozen-latest-label.raw.json", "github_releases": "frozen-releases-all.raw.json"}')
start = source.index('if sys.argv[1:] == ["freeze"]:')
end = source.index('if sys.argv[1:] == ["archive"]:')
source = source[:start] + '''if sys.argv[1:] == ["freeze"]:
    print(json.dumps({"repository": record["repository"], "version": record["version"], "tag": record["tag"],
        "commit": COMMIT, "raw_source_count": len(freeze["selected_release_raw_sources"]),
        "latest_label_excluded_semver_beta": record["upstream_latest_label"]["tag_name"],
        "status": "frozen_official_stable_identity_raw_inputs_verified_not_parity"}, indent=2))
    sys.exit(0)
''' + source[end:]
source = source.replace('f"https://codeload.github.com/egoist/mygo/zip/{COMMIT}"', 'f"https://codeload.github.com/{REPOSITORY}/zip/{COMMIT}"')
source = source.replace('f"https://api.github.com/repos/egoist/mygo/git/commits/{COMMIT}"', 'f"https://api.github.com/repos/{REPOSITORY}/git/commits/{COMMIT}"')
source = source.replace('identity = {"repository": "egoist/mygo", "version": "0.38.0", "tag": "0.38.0", "commit": COMMIT, "git_tree": tree,',
    'identity = {"repository": REPOSITORY, "version": record["version"], "tag": record["tag"], "commit": COMMIT, "git_tree": tree,')
assert 'record["library_artifact"]' not in source and "0.38.0" not in source and "emilk" not in source
assert 'identity = {"repository": REPOSITORY' in source
ast.parse(source)
destination = OUT / "acquire-mygo.py"
assert not destination.exists()
destination.write_bytes(source.encode("utf-8"))
print("Prepared MyGo acquisition; repository/version/tag/release identity asserted before writes or network")
