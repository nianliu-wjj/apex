"""Verify real reference artifacts and provenance without launching any browser."""
import base64
from datetime import datetime, timezone
import hashlib
import json
from pathlib import Path
import re
import struct

ROOT = Path(__file__).resolve().parent
OUTPUT = ROOT.parents[2] / "output/playwright/watermark-reference"
started = datetime.now(timezone.utc).isoformat()
number = max(int(p.name.split("-", 1)[0]) for p in (ROOT / "checks").iterdir()
             if p.is_dir() and p.name.split("-", 1)[0].isdigit()) + 1
folder = ROOT / "checks" / f"{number:03}-reference-integrity"
folder.mkdir(exist_ok=False)
checks = []


def require(name, condition):
    checks.append({"name": name, "passed": bool(condition)})


def identity(path):
    data = path.read_bytes()
    return {"bytes": len(data), "sha256": hashlib.sha256(data).hexdigest()}


source = json.loads((ROOT / "source-identity.json").read_text())
for item in [source["tarball"], source["browser_executable"], *source["assets"]]:
    require(f"source:{item['path']}", identity(Path(item["path"])) ==
            {"bytes": item["bytes"], "sha256": item["sha256"]})
for item in source["frozen_installed_members"]:
    saved = item["installed"]
    require(f"frozen_member:{item['tar_member']}", identity(Path(saved["path"])) ==
            {"bytes": saved["bytes"], "sha256": saved["sha256"]})
package = json.loads((ROOT / "package.json").read_text())
require("only_naive_vue_cli_dependencies", set(package["dependencies"]) == {"naive-ui", "vue", "@playwright/cli"})
require("ignore_scripts_config", "ignore-scripts=true" in (ROOT / ".npmrc").read_text())

run = json.loads((ROOT / "capture-results.json").read_text())
require("thirty_reference_captures", len(run["captures"]) == 30)
require("all_cli_operations_succeeded", all(e["exit_code"] == 0 for e in run["executions"]))
require("five_named_sessions_closed", sum("close" in e["command"] for e in run["executions"]) == 5)
require("five_complete_traces_stopped", sum("tracing-stop" in e["command"] for e in run["executions"]) == 5)
require("no_apex_equivalence_or_tolerance", run["apex_equivalence_evaluated"] is False and run["pixel_tolerance_used"] is False)
traces = []
for item in run["executions"]:
    result = json.loads((ROOT / "checks" / item["check"] / "result.json").read_text())
    require(f"execution:{item['check']}", all(result[k] == item[k] for k in result))
    if "tracing-stop" in item["command"]:
        text = (ROOT / "checks" / item["check"] / "stdout.log").read_text()
        paths = re.findall(r"\[(Trace|Network log)\]\(([^)]+)\)", text)
        require(f"trace_files:{item['check']}", len(paths) == 2 and all(
            (OUTPUT / name.replace("\\", "/")).is_file() for _, name in paths))
        traces.append({"check": item["check"], "files": [name for _, name in paths]})

cases = json.loads((ROOT / "cases.json").read_text())
require("six_shared_cases", [c["name"] for c in cases] == ["default", "rotated", "fractional", "gap-ink", "empty", "alpha0"])
expected_sizes = {"default": "32px auto", "rotated": "200px auto", "fractional": "34.3px auto",
                  "gap-ink": "48px auto", "empty": "32px auto", "alpha0": "32px auto"}
observations = []
for scale in [1, 1.25, 1.5, 1.75, 2]:
    directory = OUTPUT / f"dpi-{scale}"
    config = json.loads((OUTPUT / f"config-dpi-{scale}.json").read_text())
    require(f"context_dpi:{scale}", config["browser"]["contextOptions"]["deviceScaleFactor"] == scale)
    font = json.loads((directory / "platform-fonts.json").read_text())
    require(f"actual_arial_probe:{scale}", font["fonts"]["fonts"] == [{"familyName": "Arial",
        "postScriptName": "ArialMT", "isCustomFont": False, "glyphCount": 31}])
    activation = json.loads((directory / "activated-under.json").read_text())
    require(f"actual_under_click:{scale}", activation["clicks"] == 1 and activation["case"]["name"] == "alpha0")
    for case in cases:
        name = case["name"]
        capture = json.loads((directory / f"{name}.json").read_text())
        tile = capture["tile"]
        png = (directory / f"{name}.tile.png").read_bytes()
        rgba = (directory / f"{name}.tile.rgba").read_bytes()
        screenshot = (directory / f"{name}.frame.png").read_bytes()
        require(f"case_and_dpi:{scale}:{name}", capture["case"] == case and capture["deviceScale"] == scale)
        require(f"actual_dom:{scale}:{name}", capture["mounted"]["backgroundSize"] == expected_sizes[name]
                and capture["mounted"]["pointerEvents"] == "none"
                and capture["mounted"]["bounds"] == [8, 8, 320, 192])
        require(f"no_component_error:{scale}:{name}", capture["errors"] == [])
        require(f"original_data_url:{scale}:{name}", png == base64.b64decode(tile["dataURL"].split(",", 1)[1], validate=True))
        require(f"browser_rgba:{scale}:{name}", rgba == base64.b64decode(tile["rgbaBase64"], validate=True)
                and len(rgba) == tile["width"] * tile["height"] * 4 == tile["bytes"])
        require(f"tile_png_dimensions:{scale}:{name}", png[:8] == b"\x89PNG\r\n\x1a\n" and
                struct.unpack(">II", png[16:24]) == (tile["width"], tile["height"]))
        require(f"hires_screenshot_dimensions:{scale}:{name}", screenshot[:8] == b"\x89PNG\r\n\x1a\n" and
                struct.unpack(">II", screenshot[16:24]) == (int(320 * scale), int(192 * scale)))
        nonzero = sum(rgba[i] != 0 for i in range(3, len(rgba), 4))
        require(f"actual_alpha:{scale}:{name}", nonzero == tile["nonzeroAlpha"] and
                ((not any(rgba)) if name in {"empty", "alpha0"} else nonzero > 0))
        require(f"saved_tile_identity:{scale}:{name}", capture["artifact_identity"] == {
            "tile_png": identity(directory / f"{name}.tile.png"),
            "tile_rgba": identity(directory / f"{name}.tile.rgba")})
    require(f"empty_and_zero_alpha_same_png:{scale}", (directory / "empty.tile.png").read_bytes() ==
            (directory / "alpha0.tile.png").read_bytes())
    require(f"empty_and_zero_alpha_same_frame:{scale}", (directory / "empty.frame.png").read_bytes() ==
            (directory / "alpha0.frame.png").read_bytes())
    gap = json.loads((directory / "gap-ink.json").read_text())
    rgba = (directory / "gap-ink.tile.rgba").read_bytes()
    width, height = gap["tile"]["width"], gap["tile"]["height"]
    gap_ink = sum(rgba[(y * width + x) * 4 + 3] != 0 for y in range(height)
                  for x in range(width) if x >= 32 * scale)
    require(f"actual_ink_in_gap:{scale}", gap_ink > 0)
    fractional = json.loads((directory / "fractional.json").read_text())
    observations.append({"deviceScale": scale, "fractional_tile_px": [fractional["tile"]["width"], fractional["tile"]["height"]],
                         "actual_background_size": fractional["mounted"]["backgroundSize"],
                         "gap_ink_right_of_nominal_width": gap_ink, "browser": font["version"]})

require("session_list_empty", json.loads((ROOT / "checks/905-session-list/stdout.log").read_text())["browsers"] == [])
require("server_explicitly_stopped", json.loads((ROOT / "server-run.json").read_text())["final_close_exit_code"] == 0)
require("server_process_inactive", json.loads((ROOT / "cleanup-confirmation-final.json").read_text())["process_active"] is False)
listener = json.loads((ROOT / "cleanup-listener-verification.json").read_text())
require("server_pid_and_listener_absent", listener["ProcessObserved"] is False and listener["ListenerCount"] == 0)
require("raw_failures_preserved", all((ROOT / f"checks/{name}/stdout.log").exists() and
        (ROOT / f"checks/{name}/stderr.log").exists() for name in
        ["010-fonts-cdp", "014-real-capture", "023-platform-fonts-dpi-1", "026-real-capture-fixed", "903-prepare-configs"]))
require("bootstrap_provenance_preserved", (ROOT / "checks/013-real-capture/bootstrap-result.json").is_file() and
        (ROOT / "checks/013-real-capture/bootstrap-output.log").is_file())
passed = all(item["passed"] for item in checks)
verification = {"recorded_utc": datetime.now(timezone.utc).isoformat(), "reference_integrity_passed": passed,
    "checks": checks, "captured_cases": 30, "cli_operations": len(run["executions"]),
    "observations": observations, "traces": traces,
    "reference_authority": "actual unmodified frozen Naive NWatermark, Vue, browser Canvas/CSS",
    "boundaries": {"apex_loaded": False, "apex_pixel_equivalence_evaluated": False,
        "epsilon_or_pixel_tolerance_used": False, "native_watermark_acceptance": False,
        "frame_rate_acceptance": False, "physical_monitor_dpi_acceptance": False,
        "all_watermark_features_complete": False, "whole_project_full_parity": False,
        "macos_tested": False, "linux_tested": False,
        "exact_canvas_font_file_independently_exposed": False,
        "browser_distribution_fully_locked": False},
    "source_identity": "source-identity.json", "reference_results": "capture-results.json"}
(ROOT / "verification.json").write_text(json.dumps(verification, indent=2) + "\n", encoding="utf-8")
summary = {"passed": passed, "assertions": len(checks), "failed": [c["name"] for c in checks if not c["passed"]],
           "captured_cases": 30, "cli_operations": len(run["executions"]),
           "browser_launched_by_audit": False, "cargo_executed": False, "production_mutated": False}
text = json.dumps(summary) + "\n"
(folder / "stdout.log").write_text(text, encoding="utf-8")
(folder / "stderr.log").write_bytes(b"")
(folder / "exit.txt").write_text("0\n" if passed else "1\n", encoding="ascii")
(folder / "result.json").write_text(json.dumps({"command": ["python", "audit-reference.py"],
    "cwd": str(ROOT), "started_utc": started, "finished_utc": verification["recorded_utc"],
    "exit_code": 0 if passed else 1, **summary}, indent=2) + "\n", encoding="utf-8")
candidate_paths = [p for p in ROOT.iterdir() if p.is_file() and p.name != "artifact-manifest.json"]
candidate_paths += [p for p in (ROOT / "checks").rglob("*") if p.is_file()]
critical_paths = [Path(item["path"]) for item in source["assets"]]
critical_paths += [Path(item["installed"]["path"]) for item in source["frozen_installed_members"]]
candidate_paths = sorted(set(candidate_paths + critical_paths))
artifacts = [{"scope": "candidate", "path": p.relative_to(ROOT).as_posix(), **identity(p)} for p in candidate_paths]
artifacts += [{"scope": "output", "path": p.relative_to(OUTPUT).as_posix(), **identity(p)}
              for p in sorted(OUTPUT.rglob("*")) if p.is_file()]
(ROOT / "artifact-manifest.json").write_text(json.dumps(artifacts, indent=2) + "\n", encoding="utf-8")
print(text, end="")
raise SystemExit(0 if passed else 1)
