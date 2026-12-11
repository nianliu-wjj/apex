"""Prepare exact frozen Fluent-Qt acquisition; no network or upstream execution."""
import ast
from hashlib import sha256
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
OUT = Path(__file__).resolve().parent
freeze_path = ROOT / "evidence/parity/framework-versions-2026-12-11.json"
frameworks = json.loads(freeze_path.read_bytes())["frameworks"]
record = next(row for row in frameworks if row["id"] == "fluent-qt")
assert record["repository"] == "https://github.com/calvinhxx/Fluent-Qt"
assert record["version"] == "1.13.2" and record["tag"] == "v1.13.2"
assert record["source_commit"] == "33ab5725a2dfbf78f75971d55b6495f8491afd5c"
assert record["selected_release"]["id"] == 473741295
template = ROOT / "target/reference/mygo-inventory-proposed/acquire-mygo.py"
raw = template.read_bytes()
source = raw.decode("utf-8").replace("mygo", "fluent-qt").replace("egoist/fluent-qt", "calvinhxx/Fluent-Qt")
source = source.replace("0.11.1", record["version"]).replace("a6b1443931c10e6308c5fec726ec9544ee54bba5", record["source_commit"])
source = source.replace("465775667", str(record["selected_release"]["id"]))
old = 'names = {"github_release": "frozen-stable-release.raw.json", "git_refs": "frozen-git-refs.raw.txt", "github_latest_release": "frozen-latest-label.raw.json", "github_releases": "frozen-releases-all.raw.json"}'
new = 'names = {"github_latest_release": "frozen-latest-release.raw.json", "github_releases": "frozen-releases-all.raw.json", "git_tags": "frozen-git-tags.raw.txt"}'
assert old in source
source = source.replace(old, new)
old = '        "latest_label_excluded_semver_beta": record["upstream_latest_label"]["tag_name"],\n'
assert old in source
source = source.replace(old, '        "annotated_tag": "908e001616696405e215fcc1bc336433c1cfa1f5",\n')
old = 'put_immutable("frozen-version-identity.json", (json.dumps(freeze, indent=2) + "\\n").encode())'
new = '''latest = json.loads((OUT / "frozen-latest-release.raw.json").read_bytes())
assert latest["id"] == record["selected_release"]["id"] and latest["tag_name"] == record["tag"]
assert latest["draft"] is False and latest["prerelease"] is False
refs = (OUT / "frozen-git-tags.raw.txt").read_text(encoding="utf-8").splitlines()
TAG_OBJECT = "908e001616696405e215fcc1bc336433c1cfa1f5"
assert TAG_OBJECT + "\\trefs/tags/" + record["tag"] in refs
assert COMMIT + "\\trefs/tags/" + record["tag"] + "^{}" in refs
freeze["annotated_tag_object"] = TAG_OBJECT
''' + old
assert old in source
source = source.replace(old, new)
old = 'commit_raw = git(["-C", str(git_dir), "cat-file", "commit", COMMIT])'
new = '''# Fetch the immutable annotated tag object separately, never a moving ref.
git(["-C", str(git_dir), "-c", "core.hooksPath=NUL", "-c", "fetch.writeCommitGraph=false", "-c", "maintenance.auto=false",
    "fetch", "--no-tags", "--depth=1", "--filter=blob:none", "--no-write-fetch-head", record["repository"] + ".git", TAG_OBJECT])
tag_raw = git(["-C", str(git_dir), "cat-file", "tag", TAG_OBJECT])
assert sha1(b"tag " + str(len(tag_raw)).encode() + b"\\0" + tag_raw).hexdigest() == TAG_OBJECT
assert tag_raw.splitlines()[:3] == [("object " + COMMIT).encode(), b"type commit", ("tag " + record["tag"]).encode()]
put_immutable("official-tag.raw", tag_raw)
''' + old
assert old in source
source = source.replace(old, new)
old = 'identity = {"repository": REPOSITORY, "version": record["version"], "tag": record["tag"], "commit": COMMIT, "git_tree": tree,'
new = old + '\n    "annotated_tag": {"object_sha1": TAG_OBJECT, "bytes": len(tag_raw), "sha256": sha256(tag_raw).hexdigest(), "points_to_commit": COMMIT, "git_object_sha1_verified": True},'
assert old in source
source = source.replace(old, new)
source = source.replace('"upstream_executed": False', '"upstream_executed": False, "cmake_executed": False, "qt_executed": False')
assert "mygo" not in source and "egoist" not in source and "0.11.1" not in source
ast.parse(source)
destination = OUT / "acquire-fluent-qt.py"
assert not destination.exists()
destination.write_bytes(source.encode())
identity = {"template": template.relative_to(ROOT).as_posix(), "template_bytes": len(raw), "template_sha256": sha256(raw).hexdigest(),
    "selected_framework": record["id"], "repository": record["repository"], "version": record["version"], "tag": record["tag"],
    "commit": record["source_commit"], "script_sha256": sha256(source.encode()).hexdigest(), "network_executed": False, "upstream_executed": False}
destination = OUT / "acquisition-preparation.json"
assert not destination.exists()
destination.write_bytes((json.dumps(identity, indent=2) + "\n").encode())
print(json.dumps(identity, indent=2))
