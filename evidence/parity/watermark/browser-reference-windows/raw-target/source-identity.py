"""Freeze the isolated inputs and installed package identities; no production access."""
from datetime import datetime, timezone
import hashlib
import json
from pathlib import Path
import tarfile
import winreg

ROOT = Path(__file__).resolve().parent
WORKSPACE = ROOT.parents[2]
TARBALL = ROOT.parent / "latest-2026-12-11/ecosystem/naive-ui-2.45.3.tgz"
OUTPUT = WORKSPACE / "output/playwright/watermark-reference"


def identity(path):
    data = path.read_bytes()
    return {"path": str(path), "bytes": len(data), "sha256": hashlib.sha256(data).hexdigest(),
            "lf_sha256": hashlib.sha256(data.replace(b"\r\n", b"\n")).hexdigest()}


tarball = identity(TARBALL)
assert tarball["sha256"] == "66d5641c5a47ef3422cad2fa427f404c89392a3ea5e7184f43ebe1cf01be7709"
members = ["package.json", "dist/index.prod.js", "es/watermark/src/Watermark.mjs",
           "es/watermark/src/Watermark.d.ts", "es/watermark/src/styles/index.cssr.mjs",
           "es/watermark/styles/light.mjs"]
frozen = []
with tarfile.open(TARBALL) as archive:
    for name in members:
        data = archive.extractfile(f"package/{name}").read()
        installed = ROOT / "node_modules/naive-ui" / name
        assert installed.read_bytes() == data, name
        frozen.append({"tar_member": f"package/{name}", "installed": identity(installed)})

lock = json.loads((ROOT / "package-lock.json").read_text(encoding="utf-8"))
packages = []
for name, entry in lock["packages"].items():
    if not name:
        continue
    package = ROOT / name / "package.json"
    installed = package.exists()
    actual = json.loads(package.read_text(encoding="utf-8")) if installed else None
    assert not installed or actual["version"] == entry["version"], name
    packages.append({"path": name, "version": entry["version"], "resolved": entry.get("resolved"),
                     "integrity": entry.get("integrity"), "installed": installed,
                     "package_json_identity": identity(package) if installed else None,
                     "package_scripts_declared": actual.get("scripts", {}) if installed else None})

fonts = []
with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE,
                    r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Fonts") as key:
    for label in ["Arial (TrueType)", "Arial Bold (TrueType)", "Arial Italic (TrueType)"]:
        filename, kind = winreg.QueryValueEx(key, label)
        font = Path("C:/Windows/Fonts") / filename
        fonts.append({"registry_name": label, "registry_filename": filename,
                      "registry_type": kind, "font_identity": identity(font)})

assets = [".npmrc", "package.json", "package-lock.json", "index.html", "reference.css",
          "reference.js", "cases.json", "server.mjs", "capture-cases.py", "fonts.cdp.js",
          "run-command.py", "source-identity.py", "node_modules/vue/dist/vue.global.prod.js",
          "node_modules/@playwright/cli/playwright-cli.js"]
result = {
    "recorded_utc": datetime.now(timezone.utc).isoformat(),
    "source_package": "naive-ui@2.45.3", "vue": "3.5.34", "cli": "0.1.26",
    "cli_transitive_playwright": "1.66.0-alpha-2026-12-10",
    "browser_channel": "installed Microsoft Edge", "tarball": tarball,
    "frozen_installed_members": frozen, "assets": [identity(ROOT / name) for name in assets],
    "npm_lock": packages,
    "npm_install": {"ignore_scripts": True, "registry": "https://registry.npmjs.org/",
                    "execution_record": "checks/002-npm-install/result.json"},
    "browser_executable": identity(Path("C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe")),
    "fonts": fonts,
    "font_boundary": "CDP confirms ArialMT for the actual DOM font probe. Canvas requests Arial; exact Canvas font-file selection is not independently exposed by CDP.",
    "browser_boundary": "Installed Edge is identified by executable digest plus captured CDP Browser.getVersion; the complete browser distribution is not locked.",
    "production_modified": False, "cargo_executed": False, "build_scripts_executed": False,
}
(ROOT / "source-identity.json").write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
print(json.dumps({"verified_frozen_members": len(frozen), "locked_packages": len(packages),
                  "installed_packages": sum(item["installed"] for item in packages),
                  "source_identity": "source-identity.json"}))
