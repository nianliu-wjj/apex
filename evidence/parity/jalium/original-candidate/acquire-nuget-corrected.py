"""Read official fixed NuGet metapackage metadata/data; never restore or execute it."""
import base64
import gzip
from datetime import datetime, timezone
from hashlib import sha1, sha256, sha512
import json
from pathlib import Path
from urllib.error import HTTPError
from urllib.parse import urlparse
from urllib.request import Request, urlopen
from zipfile import ZipFile
from io import BytesIO
import xml.etree.ElementTree as ET

OUT = Path(__file__).resolve().parent
COMMIT = "73d582762a99e6eec320739b0c79d530aeab16ff"
SOURCE = OUT / "repository-source" / ("Jalium.UI-" + COMMIT)
project = "src/packaging/Jalium.UI/Jalium.UI.csproj"
raw_project = (SOURCE / project).read_bytes()
official = {row["path"]: row for row in json.loads((OUT / "official-full-tree.json").read_bytes())["tree"]}
assert sha1(b"blob " + str(len(raw_project)).encode() + b"\0" + raw_project).hexdigest() == official[project]["sha"]
assert b"<!DOCTYPE" not in raw_project and b"<!ENTITY" not in raw_project
root = ET.fromstring(raw_project)
assert root.find(".//PackageId").text == "Jalium.UI" and root.find(".//IncludeBuildOutput").text == "false"
package_id, version = "jalium.ui", "26.11.2"
HERE = OUT / "nuget-corrected"
assert not HERE.exists(), "never refresh fixed NuGet acquisition"
HERE.mkdir()


def put(name, raw):
    path = HERE / name
    assert not path.exists() and path.resolve().is_relative_to(HERE)
    path.write_bytes(raw)


def http(name, url, limit=4 * 1024 * 1024):
    assert urlparse(url).scheme == "https" and urlparse(url).hostname in ("api.nuget.org", "globalcdn.nuget.org"), url
    try:
        with urlopen(Request(url, headers={"User-Agent": "Apex-static-source-audit"}), timeout=20) as response:
            raw, status, headers, final_url = response.read(limit + 1), response.status, list(response.headers.items()), response.url
    except HTTPError as error:
        raw, status, headers, final_url = error.read(limit + 1), error.code, list(error.headers.items()), error.url
    except Exception as error:
        put(name + ".error.json", (json.dumps({"url": url, "error": str(error), "error_type": type(error).__name__, "http_body_observed": False}, indent=2) + "\n").encode())
        raise
    put(name + ".raw", raw)
    put(name + ".json", (json.dumps({"url": url, "final_url": final_url, "status": status, "headers": headers,
        "bytes": len(raw), "sha256": sha256(raw).hexdigest(), "observed_at_utc": datetime.now(timezone.utc).isoformat()}, indent=2) + "\n").encode())
    assert len(raw) <= limit, "bounded NuGet response exceeded; raw preserved"
    if status != 200:
        return None
    if raw.startswith(b"\x1f\x8b"):
        with gzip.GzipFile(fileobj=BytesIO(raw)) as handle:
            decoded = handle.read(limit + 1)
        assert len(decoded) <= limit, "bounded gzip metadata exceeded"
        put(name + ".decoded.raw", decoded)
        put(name + ".decoded.json", (json.dumps({"raw_response_sha256": sha256(raw).hexdigest(), "bytes": len(decoded), "sha256": sha256(decoded).hexdigest(), "gzip_decoded_only": True}, indent=2) + "\n").encode())
        return decoded
    return raw


index_raw = http("version-index", f"https://api.nuget.org/v3-flatcontainer/{package_id}/index.json")
index = json.loads(index_raw) if index_raw is not None else None
registration_raw = http("fixed-registration", f"https://api.nuget.org/v3/registration5-gz-semver2/{package_id}/{version}.json")
registration = json.loads(registration_raw) if registration_raw is not None else None
catalog = None
if registration is not None:
    entry = registration.get("catalogEntry")
    if isinstance(entry, str):
        raw = http("fixed-catalog", entry)
        catalog = json.loads(raw) if raw is not None else None
    elif isinstance(entry, dict):
        catalog = entry
available = index is not None and version in index.get("versions", [])
package_raw = http("fixed-metapackage", f"https://api.nuget.org/v3-flatcontainer/{package_id}/{version}/{package_id}.{version}.nupkg", 8 * 1024 * 1024) if available else None
nuspec, package_names = None, []
if package_raw is not None:
    put(f"{package_id}.{version}.nupkg", package_raw)
    with ZipFile(BytesIO(package_raw)) as archive:
        infos = archive.infolist()
        seen = set()
        for info in infos:
            name = info.filename
            assert name and "\\" not in name and not name.startswith("/") and all(x not in ("", ".", "..") for x in name.removesuffix("/").split("/"))
            assert name.casefold() not in seen and not info.flag_bits & 1 and info.file_size <= 8 * 1024 * 1024
            seen.add(name.casefold())
            if info.is_dir():
                continue
            raw = archive.read(info)
            package_names.append({"path": name, "bytes": len(raw), "sha256": sha256(raw).hexdigest()})
            if name.endswith(".nuspec"):
                assert nuspec is None and b"<!DOCTYPE" not in raw and b"<!ENTITY" not in raw
                put("fixed-package.nuspec", raw)
                nuspec_root = ET.fromstring(raw)
                nuspec = [{"tag": node.tag, "attributes": node.attrib, "text": node.text} for node in nuspec_root.iter()]
    if catalog is not None and catalog.get("packageHash") is not None:
        assert catalog.get("packageHashAlgorithm") == "SHA512"
        assert base64.b64encode(sha512(package_raw).digest()).decode() == catalog["packageHash"]
        hash_verified = True
    else:
        hash_verified = False
else:
    hash_verified = False
record = {"repository": "VeryJokerJal/Jalium.UI", "git_commit": COMMIT, "package_id": "Jalium.UI", "fixed_version": version,
    "fixed_version_listed_in_observed_index": available,
    "package_bytes": len(package_raw) if package_raw is not None else None,
    "package_sha256": sha256(package_raw).hexdigest() if package_raw is not None else None,
    "official_catalog_sha512_verified": hash_verified, "catalog": catalog,
    "nuspec_elements_original": nuspec, "package_members": package_names,
    "source_metapackage_project": {"path": project, "sha256": sha256(raw_project).hexdigest(), "IncludeBuildOutput": False},
    "package_is_dependency_only_metapackage_not_entire_repository": True,
    "vcs_commit_equality_requires_explicit_nuspec_repository_commit_not_assumed": True,
    "package_assemblies_restore_or_build_executed": False, "full_parity": "not_verified"}
put("fixed-package-identity.json", (json.dumps(record, indent=2, ensure_ascii=False) + "\n").encode())
print(json.dumps({key: record[key] for key in ("package_id", "fixed_version", "fixed_version_listed_in_observed_index", "package_bytes", "package_sha256", "official_catalog_sha512_verified", "package_is_dependency_only_metapackage_not_entire_repository")}, indent=2))
