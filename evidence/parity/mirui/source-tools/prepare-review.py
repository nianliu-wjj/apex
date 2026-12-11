"""Prepare selected source contracts and open review families; execute no upstream code."""
from hashlib import sha1, sha256
import json
from pathlib import Path
import shutil

HERE = Path(__file__).resolve().parent
SOURCE = HERE / "acquisition/archive/repository-source"
MANIFEST = json.loads((HERE / "acquisition/archive/source-manifest.json").read_bytes())
FILES = {row["path"]: row for row in MANIFEST["files"]}
OUT = HERE / "selected-source"


def pin(path, anchor):
    raw = (SOURCE / path).read_bytes()
    record = FILES[path]
    assert sha256(raw).hexdigest() == record["sha256"]
    assert sha1(b"blob " + str(len(raw)).encode() + b"\0" + raw).hexdigest() == record["git_sha1"]
    lines = raw.decode("utf-8").splitlines()
    matches = [index + 1 for index, line in enumerate(lines) if anchor in line]
    assert len(matches) == 1, (path, anchor, matches)
    destination = OUT / path
    destination.parent.mkdir(parents=True, exist_ok=True)
    if destination.exists():
        assert destination.read_bytes() == raw
    else:
        shutil.copyfile(SOURCE / path, destination)
    return {**record, "line": matches[0], "anchor": anchor}


def contract(name, sources, behavior, cases, tests=()):
    return {"id": name, "sources": [pin(*source) for source in sources],
            "upstream_test_sources": [pin(*test) for test in tests], "behavior": behavior,
            "prepared_independent_cases": cases, "source_review": "selected_static_contract",
            "upstream_test_execution": "not_run", "apex_implementation_and_execution": "pending",
            "coverage_claim": False}


contracts = [
    contract("fixed-q24-8", [("src/types/fixed.rs", "pub const fn checked_ratio(numerator: i32"),
                              ("src/types/fixed.rs", "pub const fn trunc_to_int(self)")],
             "Q24.8 checked_ratio scales in i64 and truncates toward zero; zero denominator or raw overflow returns None. to_int floors negative values, trunc_to_int truncates toward zero. Public from_bits/to_bits exist.",
             [{"input": "checked_ratio(1,2)", "expected_bits": 128},
              {"input": "checked_ratio(-1,3)", "expected_bits": -85},
              {"input": "Fixed::from_bits(-85)", "expected_to_int": -1, "expected_trunc_to_int": 0},
              {"input": "checked_ratio(1,0)", "expected": "None"},
              {"input": "checked_ratio(i32::MAX,1)", "expected": "None"}],
             [("src/types/fixed.rs", "fn trunc_to_int_is_toward_zero()")]),
    contract("ecs-scheduling-access", [("src/ecs/system.rs", "pub(crate) fn check(metadata:"),
                                        ("src/ecs/system.rs", "pub fn add_with_id(&mut self, system:")],
             "ExpectComponent metadata must precede accesses. Same type and access domain conflict if either access writes; two reads are allowed. Lower priority runs first and equal priorities preserve registration order. Upstream SystemId wraps; this review does not endorse copying that allocation behavior.",
             [{"input": "register A:10, B:0, C:10", "expected_order": ["B", "A", "C"]},
              {"input": "component T read + component T read", "expected": "Ok"},
              {"input": "component T read + component T write", "expected": "Conflict"},
              {"input": "component T read + expect_component T", "expected": "ExpectAfterAccess"},
              {"input": "component T write + resource T read", "expected": "Ok (different domains)"}],
             [("src/ecs/system.rs", "fn equal_run_order_preserves_insertion_order()"),
              ("src/ecs/system.rs", "fn expect_metadata_must_form_a_prefix()")]),
    contract("audio-mixer", [("src/audio/mixer.rs", "fn next_sample(&mut self)"),
                              ("src/audio/mixer.rs", "pub fn render_interleaved(&mut self")],
             "Voices advance before muted output returns zero. Zero channels fill output with zero. Master gain divides by 255; magnitudes above 12000 compress excess by four before signed i16 clamping. StopAll clears voices and unknown cues return errors.",
             [{"input": "new(bank,0)", "expected": "InvalidSampleRate"},
              {"input": "render_interleaved(nonzero buffer,0)", "expected": "all zero"},
              {"input": "muted active voice with finite duration", "expected": "zero PCM while voice advances"},
              {"input": "mixed=16000, master_gain=255", "expected_sample": 13000},
              {"input": "mixed=-16000, master_gain=255", "expected_sample": -13000},
              {"input": "StopAll", "expected_active_voice_count": 0}],
             [("src/audio/mixer.rs", "fn mute_and_stop_are_immediate()"),
              ("src/audio/mixer.rs", "fn unknown_cue_is_reported()")]),
    contract("painted-damage-baseline", [("src/ui/mod.rs", "fn set_position_inner("),
                                          ("src/ui/dirty/baseline_tests.rs", "fn set_position_subpixel_boundary_crossing()")],
             "Setting an unchanged styled position returns without Dirty. Moving before a successful render does not invent PaintedCoverage. A successfully painted baseline remains stable across multiple unpainted subpixel moves.",
             [{"input": "styled entity (12,24); set_position(12,24)", "expected": "Dirty absent"},
              {"input": "absolute child (10,20,16,16), no paint; move (15,25)", "expected": "PaintedCoverage absent"},
              {"input": "paint initial child at scale1; move x=10+200/256 then x=11+50/256 without paint", "expected_baseline_pixel_bounds": [10, 20, 26, 36]}],
             [("src/ui/mod.rs", "fn unchanged_position_does_not_invalidate_widget()"),
              ("src/ui/dirty/baseline_tests.rs", "fn set_position_does_not_invent_a_painted_baseline()")]),
    contract("mrvm-validation", [("mirvm/src/format.rs", "pub fn verify_module<'a>(")],
             "MRVM verifier rejects truncated input, bad magic, unsupported major/minor, wrong schema ABI, CRC mismatch and disallowed capabilities before returning a ModuleView. Other instruction/stack/runtime limits still require separate semantic review. MIRX container-format exclusion does not exclude MRVM validation or runtime.",
             [{"input": "less than MRVM_HEADER_LEN+4 bytes", "expected": "Truncated"},
              {"input": "adequate header with wrong magic", "expected": "BadMagic"},
              {"input": "valid magic with unsupported version", "expected": "UnsupportedVersion"},
              {"input": "supported version with wrong ABI", "expected": "AbiFingerprintMismatch"},
              {"input": "valid ABI but corrupted payload CRC", "expected": "ChecksumMismatch"},
              {"input": "valid CRC declaring capability outside allowed mask", "expected": "CapabilityDenied"}]),
    contract("schema-abi", [("mirui-schema/src/lib.rs", "pub const fn schema_abi_fingerprint()")],
             "Schema ABI computes a deterministic fingerprint from built-in descriptions. Upstream tests check nonzero repeatability and changed enchant wire layout/scheduling. The selected review does not establish complete API catalog coverage.",
             [{"input": "same schema descriptions twice", "expected": "equal nonzero fingerprint"},
              {"input": "change enchant id/name/run_before_props/args", "expected": "fingerprint changes"}],
             [("mirui-schema/src/lib.rs", "fn fingerprint_is_nonzero_and_deterministic()"),
              ("mirui-schema/src/lib.rs", "fn enchant_abi_changes_with_wire_layout_and_scheduling()")]),
]

family_paths = {
    "core-storage-reactive-model-i18n-timing": ["src/core/reactive", "src/core/model", "src/core/i18n", "src/core/storage", "src/core/timer", "src/core/time"],
    "ecs-systems-events-entities": ["src/ecs", "mirui-schema/src/ecs.rs", "miril/src/system.rs"],
    "ui-layout-style-widgets-input-text-navigation-accessibility": ["src/ui", "src/input", "src/text", "mirui-schema/src/widget.rs", "mirui-schema/src/layout.rs"],
    "render-surfaces-damage-effects-vectors": ["src/render", "src/surface", "src/ui/render_system.rs"],
    "animation-audio-resource-persistence": ["src/anim", "src/audio", "src/core/resource", "src/core/persistence"],
    "app-platform-desktop-web-backends": ["src/app", "src/api", "src/render/backends", "docs/backend-targets.md"],
    "miril-language-hir-inference-thir": ["miril/src/hir", "miril/src/infer", "miril/src/thir", "miril/src/resolve_names"],
    "mircc-safe-rust-compiler-bindgen-lowering": ["mircc/src/frontend.rs", "mircc/src/lower", "mircc/src/codegen", "mircc/src/bindgen.rs"],
    "mrvm-verification-execution-budget-sandbox-hot-swap": ["mirvm/src/format.rs", "mirvm/src/runtime.rs", "mirvm/src/exec.rs", "mirvm/src/native.rs"],
    "schema-api-abi-catalog": ["mirui-schema/src/lib.rs", "mirui-schema/src/api", "mirui-schema/src/style.rs"],
    "preview-studio-inspection": ["src/preview", "mirvm/src/runtime.rs"],
    "live-protocol-hot-reload-mirroring-transports": ["extensions/live/src/wire", "extensions/live/src/device", "extensions/live/src/host"],
    "sprite-stack-assets-terrain-raster-viewport-widget": ["extensions/sprite-stack/src"],
    "tests-fixtures-examples-logging-diagnostics": ["tests", "gallery/examples", "src/core/log", "src/core/perf"],
}
families = []
for name, paths in family_paths.items():
    verified = []
    for path in paths:
        matches = [item for item in FILES if item == path or item.startswith(path + "/")]
        assert matches, path
        verified.append({"path": path, "source_file_count": len(matches)})
    families.append({"id": name, "verified_source_paths": verified, "semantic_review": "pending",
                     "apex_implementation": "pending", "acceptance": "not_verified"})

review = {"repository": "W-Mai/mirui", "version": "v0.61.1", "commit": MANIFEST["commit"],
          "root_tree": MANIFEST["root_tree"], "exclusions": ["bare-metal MCU", "NuttX", "ESP32", "MIRX format"],
          "exclusions_apply_only_to": "features exclusively implementing those four targets/formats",
          "shared_no_std_generic_assets_vm_language_live_functions": "remain in scope",
          "selected_contracts": contracts, "remaining_review_families": families,
          "family_list_is_complete_semantic_denominator": False,
          "lexical_candidates_are_coverage_denominator": False, "legacy_40_rows_are_coverage_denominator": False,
          "feature_coverage": "not_verified", "performance_acceptance": None}
(HERE / "semantic-review.json").write_text(json.dumps(review, indent=2, ensure_ascii=False) + "\n", encoding="utf-8", newline="\n")
for path in ["LICENSE", "Cargo.toml", "README.md"]:
    pin(path, {"LICENSE": "MIT License", "Cargo.toml": 'name = "mirui"', "README.md": "## Quick Start"}[path])
print(json.dumps({"selected_contract_count": len(contracts), "open_family_count": len(families),
                  "selected_files": len([p for p in OUT.rglob("*") if p.is_file()]), "upstream_executed": False}))
