"""Verify the fixed official NuGet metapackage offline; default mode never writes.

The nupkg is inert data, not an entire-repository or runtime conformance proof.
"""
import argparse
import base64
import gzip
from hashlib import sha256, sha512
from io import BytesIO
import json
from pathlib import Path
import stat
import xml.etree.ElementTree as ET
from zipfile import ZipFile

assert __debug__
ROOT = next(parent for parent in Path(__file__).resolve().parents
    if (parent / "Cargo.toml").is_file() and (parent / "crates").is_dir())
FORMAL_ROOT = Path(__file__).resolve().parents[1]
BASE = FORMAL_ROOT / "evidence/parity/jalium"
OUT = BASE / "original-candidate"
CACHE = ROOT / "target/reference/jalium-inventory-proposed"
COMMIT = "73d582762a99e6eec320739b0c79d530aeab16ff"
VERSION = "26.11.2"
REPO = "https://github.com/VeryJokerJal/Jalium.UI"
HERE = OUT / "nuget-corrected"
parser = argparse.ArgumentParser(description=__doc__)
args = parser.parse_args()
args.write = False


def output(name, raw):
    path = OUT / name
    assert not path.is_symlink()
    if args.write and not path.exists():
        path.write_bytes(raw)
    else:
        assert path.read_bytes() == raw, name


def response(name):
    raw = (HERE / (name + ".raw")).read_bytes()
    receipt = json.loads((HERE / (name + ".json")).read_bytes())
    assert receipt["status"] == 200 and len(raw) == receipt["bytes"]
    assert sha256(raw).hexdigest() == receipt["sha256"]
    assert receipt["url"].startswith("https://api.nuget.org/")
    if raw.startswith(b"\x1f\x8b"):
        with gzip.GzipFile(fileobj=BytesIO(raw)) as handle:
            decoded = handle.read(4 * 1024 * 1024 + 1)
        assert len(decoded) <= 4 * 1024 * 1024
        assert (HERE / (name + ".decoded.raw")).read_bytes() == decoded
        identity = json.loads((HERE / (name + ".decoded.json")).read_bytes())
        assert identity["raw_response_sha256"] == sha256(raw).hexdigest()
        assert identity["sha256"] == sha256(decoded).hexdigest() and identity["bytes"] == len(decoded)
        return decoded
    return raw


index = json.loads(response("version-index"))
registration = json.loads(response("fixed-registration"))
catalog = json.loads(response("fixed-catalog"))
assert VERSION in index["versions"]
assert registration["catalogEntry"] == catalog["@id"]
assert catalog["id"] == "Jalium.UI" and catalog["version"] == VERSION
assert catalog["listed"] and not catalog["isPrerelease"]
assert catalog["repository"]["url"] == REPO and catalog["repository"]["commit"] == COMMIT
package = response("fixed-metapackage")
assert package == (HERE / f"jalium.ui.{VERSION}.nupkg").read_bytes()
assert sha256(package).hexdigest() == "472162fdff9c1bc9c5a5a0f0b9e6246b767ede1cd20d9dc99053a9b0cc00e7b0"
assert len(package) == catalog["packageSize"] == 30960
assert catalog["packageHashAlgorithm"] == "SHA512"
assert base64.b64encode(sha512(package).digest()).decode() == catalog["packageHash"]
members, seen, total, nuspec = [], set(), 0, None
with ZipFile(BytesIO(package)) as archive:
    for info in archive.infolist():
        name = info.filename
        assert name and not name.startswith("/") and "\\" not in name
        assert all(part not in ("", ".", "..") for part in name.removesuffix("/").split("/"))
        assert name.casefold() not in seen and not info.flag_bits & 1
        assert not stat.S_ISLNK(info.external_attr >> 16) and info.file_size <= 8 * 1024 * 1024
        seen.add(name.casefold())
        total += info.file_size
        assert total <= 16 * 1024 * 1024
        if info.is_dir():
            continue
        raw = archive.read(info)
        assert len(raw) == info.file_size
        members.append({"path": name, "bytes": len(raw), "sha256": sha256(raw).hexdigest()})
        assert not name.lower().endswith((".dll", ".exe", ".so", ".dylib")), "metapackage unexpectedly contains an implementation assembly"
        if name.endswith(".nuspec"):
            assert nuspec is None
            nuspec = raw
assert nuspec == (HERE / "fixed-package.nuspec").read_bytes()
assert b"<!DOCTYPE" not in nuspec and b"<!ENTITY" not in nuspec
root = ET.fromstring(nuspec)
nodes = {node.tag.rsplit("}", 1)[-1]: node for node in root.iter()}
assert nodes["id"].text == "Jalium.UI" and nodes["version"].text == VERSION
assert nodes["repository"].attrib == {"type": "git", "url": REPO, "commit": COMMIT}
identity = json.loads((HERE / "fixed-package-identity.json").read_bytes())
assert identity["package_members"] == members and identity["catalog"] == catalog
assert identity["git_commit"] == COMMIT and identity["fixed_version"] == VERSION
assert identity["package_sha256"] == sha256(package).hexdigest() and identity["official_catalog_sha512_verified"]
assert identity["package_is_dependency_only_metapackage_not_entire_repository"]
source = CACHE / "repository-source" / ("Jalium.UI-" + COMMIT)
path = identity["source_metapackage_project"]["path"]
raw_project = (source / path).read_bytes()
manifest = {line.split("  ", 1)[1]: line.split("  ", 1)[0]
    for line in (OUT / "repository-manifest.sha256").read_text().splitlines()}
assert sha256(raw_project).hexdigest() == manifest[path] == identity["source_metapackage_project"]["sha256"]
assert b"<!DOCTYPE" not in raw_project and b"<!ENTITY" not in raw_project
project = ET.fromstring(raw_project)
assert project.find(".//PackageId").text == "Jalium.UI"
assert project.find(".//IncludeBuildOutput").text == "false"
dependencies = [{"attributes_original": node.attrib} for node in root.iter() if node.tag.rsplit("}", 1)[-1] == "dependency"]
record = {"repository": "VeryJokerJal/Jalium.UI", "fixed_version": VERSION, "git_commit": COMMIT,
    "package_bytes": len(package), "package_sha256": sha256(package).hexdigest(),
    "official_catalog_sha512_verified": True, "explicit_catalog_and_nuspec_vcs_commit_equal": True,
    "nuget_published": catalog["published"], "nuget_catalog_commit_timestamp": catalog["catalog:commitTimeStamp"],
    "github_release_published": "2026-12-08T13:21:37Z", "package_member_count": len(members),
    "package_members": members, "dependencies_original": dependencies,
    "source_project_sha256": sha256(raw_project).hexdigest(), "project_url_gallery_is_separate_from_repository_url": True,
    "signature_p7s_cryptographic_trust_or_runtime_assemblies_not_verified": True,
    "repository_identity_does_not_certify_each_dependency_package_binary": True,
    "package_is_dependency_only_metapackage_not_entire_repository": True,
    "dotnet_nuget_restore_or_package_execution": False, "functional_denominator": "not_established", "full_parity": "not_verified"}
raw = (json.dumps(record, indent=2, ensure_ascii=False) + "\n").encode()
output("package-review.json", raw)
print(json.dumps({key: record[key] for key in ("repository", "fixed_version", "git_commit", "package_bytes", "package_sha256",
    "official_catalog_sha512_verified", "explicit_catalog_and_nuspec_vcs_commit_equal", "package_member_count",
    "package_is_dependency_only_metapackage_not_entire_repository", "full_parity")}, indent=2))
