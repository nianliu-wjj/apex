"""Prepare the exact browser contexts without replacing existing captures."""
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parent
OUTPUT = ROOT.parents[2] / "output/playwright/watermark-reference"
OUTPUT.mkdir(parents=True, exist_ok=True)
for scale in [1, 1.25, 1.5, 1.75, 2]:
    config = {"browser": {"browserName": "chromium",
              "launchOptions": {"channel": "msedge", "headless": True},
              "contextOptions": {"viewport": {"width": 560, "height": 360}, "deviceScaleFactor": scale}},
              "outputDir": str(OUTPUT)}
    data = (json.dumps(config, indent=2) + "\n").encode("utf-8")
    path = OUTPUT / f"config-dpi-{scale}.json"
    if path.exists():
        assert json.loads(path.read_bytes()) == config, path
    else:
        path.write_bytes(data)
print(json.dumps({"contexts": 5, "output": str(OUTPUT)}))
