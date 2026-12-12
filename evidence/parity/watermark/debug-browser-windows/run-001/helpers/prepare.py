"""Prepare a new real-browser reference with unchanged frozen official assets."""
from hashlib import sha256
import json
from pathlib import Path

ROOT = Path.cwd().resolve()
HERE = Path(__file__).resolve().parent
OUT = HERE / "run-001"
OUT.mkdir(parents=True, exist_ok=False)
OLD = ROOT / "evidence/parity/watermark/browser-reference-windows/raw-target"
assets = {"vendor/naive.js": "assets/naive-ui/dist/index.prod.js", "vendor/vue.js": "assets/vue/dist/vue.global.prod.js", "index.html": "index.html", "reference.css": "reference.css"}
identities = []
for target, relative in assets.items():
    raw = (OLD / relative).read_bytes()
    if target == "vendor/naive.js":
        assert len(raw) == 2236743 and sha256(raw).hexdigest() == "990226fe05d6a6e533279a7ca6dc56c814dd6e41586db2a68de85be8637534f4"
    dest = OUT / target
    dest.parent.mkdir(parents=True, exist_ok=True)
    dest.write_bytes(raw)
    identities.append({"source": (OLD / relative).relative_to(ROOT).as_posix(), "destination": target, "bytes": len(raw), "sha256": sha256(raw).hexdigest(), "raw_unchanged": True})
reference = (OLD / "reference.js").read_bytes().decode("utf-8")
anchor = "      content: item.text, rotate: item.angle,"
assert reference.count(anchor) == 1
reference = reference.replace(anchor, anchor + "\n      debug: item.debug, cross: item.cross,")
(OUT / "reference.js").write_text(reference, encoding="utf-8", newline="\n")
cases = []
for name, text, angle, cross in [("empty-zero", "", 0, False), ("empty-ninety", "", 90, False), ("empty-forty-five", "", 45, False), ("empty-negative-ninety", "", -90, False), ("alpha-zero", "A", 0, False), ("alpha-ninety", "A", 90, False), ("newline-zero", "\n", 0, False), ("cross-empty-ninety", "", 90, True)]:
    cases.append({"name": name, "text": text, "angle": angle, "opacity": 0 if text else 0.3, "tile": [32, 32], "gap": [0, 0], "offset": [0, 0], "fontSize": 14, "lineHeight": 14, "fontWeight": 400, "fontFamily": "Arial", "debug": True, "cross": cross})
(OUT / "cases.json").write_text(json.dumps(cases, indent=2) + "\n", encoding="utf-8")
config = {"browser": {"browserName": "chromium", "launchOptions": {"channel": "msedge", "headless": True}, "contextOptions": {"viewport": {"width": 560, "height": 360}, "deviceScaleFactor": 1.5}}, "outputDir": str(OUT / "captures")}
(OUT / "config.json").write_text(json.dumps(config, indent=2) + "\n", encoding="utf-8")
(OUT / "asset-identity.json").write_text(json.dumps({"official_assets_unmodified": True, "harness_only_added_debug_and_cross_props": True, "assets": identities, "reference_cutoff": "2026-12-11", "apex_or_native_or_performance_acceptance": False}, indent=2) + "\n", encoding="utf-8")
print(json.dumps({"prepared": len(cases), "out": str(OUT)}))
