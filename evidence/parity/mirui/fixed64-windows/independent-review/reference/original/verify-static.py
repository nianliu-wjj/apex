"""Independent arithmetic constants, LF patch reconstruction, and snapshots.

This runs no Rust. Its successful exit does not mean the candidate compiles,
its Rust tests pass, or performance parity is demonstrated.
"""

from __future__ import annotations

import hashlib
import json
import math
from pathlib import Path
import re
import struct

OUT = Path(__file__).resolve().parent
ROOT = OUT.parents[2]
MIN = -(1 << 63)
MAX = (1 << 63) - 1


def sha(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def signed_word(value: int) -> int:
    return ((value + (1 << 63)) % (1 << 64)) - (1 << 63)


def quotient(numerator: int, denominator: int) -> int:
    magnitude = abs(numerator) // abs(denominator)
    return -magnitude if (numerator < 0) != (denominator < 0) else magnitude


def f32(value: float) -> float:
    return struct.unpack("<f", struct.pack("<f", value))[0]


def write_json(path: str, value: object) -> None:
    target = (OUT / path).resolve()
    assert target.is_relative_to(OUT.resolve())
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_bytes((json.dumps(value, ensure_ascii=False, indent=2) + "\n").encode())


def main() -> None:
    proposal = json.loads((OUT / "proposal-identity.json").read_bytes())
    observations = []
    for record in proposal["apex_base_files"]:
        current = (ROOT / record["path"]).read_bytes()
        assert sha(current) == record["sha256"]
        assert (OUT / "base" / record["path"]).read_bytes() == current
        observations.append({"path": record["path"], "raw_sha256": sha(current), "production_matches_owned_base": True})
    assert all(not (ROOT / path).exists() for path in proposal["new_production_paths_absent"])
    patch = (OUT / "apex-fixed64.patch").read_text(encoding="utf-8")
    sections = re.split(r"(?=^diff --git )", patch, flags=re.M)[1:]
    assert len(sections) == 3
    reconstructed = []
    for section, path in zip(sections, proposal["patch_paths"]):
        lines = section.splitlines(True)
        assert lines[0] == f"diff --git a/{path} b/{path}\n"
        base = (OUT / "base" / path).read_bytes().replace(b"\r\n", b"\n").decode().splitlines(True) if (OUT / "base" / path).exists() else []
        result = []
        cursor = 0
        index = next(i for i, line in enumerate(lines) if line.startswith("@@ "))
        while index < len(lines):
            match = re.fullmatch(r"@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@\n", lines[index])
            assert match
            old_start = int(match.group(1)) - 1 if int(match.group(1)) else 0
            old_count = int(match.group(2) or 1)
            new_count = int(match.group(4) or 1)
            result.extend(base[cursor:old_start])
            cursor = old_start
            old_seen = new_seen = 0
            index += 1
            while index < len(lines) and not lines[index].startswith("@@ "):
                line = lines[index]
                assert line[:1] in [" ", "+", "-"]
                if line[0] in " -":
                    assert base[cursor] == line[1:]
                    cursor += 1
                    old_seen += 1
                if line[0] in " +":
                    result.append(line[1:])
                    new_seen += 1
                index += 1
            assert old_seen == old_count and new_seen == new_count
        result.extend(base[cursor:])
        final = "".join(result).encode()
        candidate = (OUT / "candidate" / path).read_bytes()
        assert final == candidate and b"\r" not in candidate
        reconstructed.append({"path": path, "bytes": len(candidate), "sha256": sha(candidate), "hunks_reconstruct_exact_lf_candidate": True})
    cases = []

    def check(label: str, actual: int | float, expected: int | float) -> None:
        assert actual == expected, (label, actual, expected)
        cases.append({"label": label, "independent_actual": actual, "hand_written_expected": expected})

    for numerator, denominator, expected in [(1, 3, 21_845), (-1, 3, -21_845), (1, -3, -21_845), (-1, -3, 21_845), (MAX, 65_536, MAX), (MIN, 65_536, MIN)]:
        check(f"ratio {numerator}/{denominator}", quotient(numerator * 65_536, denominator), expected)
    for bits, expected in [(140_737_488_355_327, 140_737_488_355_327), (140_737_488_355_328, -140_737_488_355_328), (281_474_976_710_656, 0), (MAX, -1), (MIN, 0)]:
        check(f"ordinary raw {bits}/ONE", quotient(signed_word(bits * 65_536), 65_536), expected)
    for bits, expected in [(MIN, 0), (-1, 0), (0, 0), (1, 256), (2, 362), (65_535, 65_535), (65_536, 65_536), (65_537, 65_536), (131_072, 92_681), (262_144, 131_072), (4_611_686_018_427_387_903, 549_755_813_887), (MAX, 777_472_127_993)]:
        check(f"sqrt raw {bits}", math.isqrt(bits * 65_536) if bits > 0 else 0, expected)
    for bits, expected in [(MIN, MAX), (-1, MAX), (0, MAX), (1, 16_777_216), (65_536, 65_536), (262_144, 32_768), (MAX, 0)]:
        check(f"rsqrt raw {bits}", quotient(4_294_967_296, math.isqrt(bits * 65_536)) if bits > 0 else MAX, expected)
    for lhs, rhs, expected in [(4_294_967_296, 4_294_967_296, 281_474_976_710_656), (MAX, MAX, -281_474_976_710_656), (MIN, MIN, 0), (-1, 32_768, -1)]:
        check(f"wide mul raw {lhs}*{rhs}", signed_word((lhs * rhs) // 65_536), expected)
    for lhs, rhs, expected in [(MIN, -1, 0), (140_737_488_355_328, -1, MIN), (-1, 32_768, -2)]:
        check(f"wide div raw {lhs}/{rhs}", signed_word(quotient(lhs * 65_536, rhs)), expected)
    for bits, expected in [(255, 0), (-1, -1), (-255, -1), (-256, -1), (-257, -2), (549_755_813_887, (1 << 31) - 1), (549_755_813_888, (1 << 31) - 1), (-549_755_813_889, -(1 << 31)), (MAX, (1 << 31) - 1), (MIN, -(1 << 31))]:
        check(f"narrow raw {bits}", min((1 << 31) - 1, max(-(1 << 31), bits // 256)), expected)
    for value, expected in [(42, 2_752_512), (MAX, -65_536), (MIN, 0), (1 << 48, 0), (1 << 47, MIN)]:
        check(f"from_int {value}", signed_word(value * 65_536), expected)
    check("ordinary product fits signed i64 before rescaling", ((1 << 31) ** 2) // 65_536, 70_368_744_177_664)
    check("MAX to f32", f32(f32(float(MAX)) / 65_536.0), float(1 << 47))
    check("MIN to f32", f32(f32(float(MIN)) / 65_536.0), -float(1 << 47))
    source = (OUT / "candidate/crates/apex-core/src/fixed64.rs").read_text(encoding="utf-8")
    tests = (OUT / "candidate/crates/apex-core/tests/fixed64.rs").read_text(encoding="utf-8")
    functions = re.findall(r"^    pub (?:const )?fn (\w+)\(", source, re.M)
    assert set(functions) == set(proposal["public_inherent_functions"])
    assert "pub const MAX" not in source and "pub const MIN" not in source
    assert "impl From<i64>" not in source and "impl fmt::Display" not in source
    test_names = re.findall(r"#\[test\]\nfn (\w+)\(", tests)
    assert len(test_names) == 12 and tests.count("#[test]") == 12
    assert source.count("```compile_fail") == 1
    assert tests.count("#[cfg(debug_assertions)]") == 1 and tests.count("#[cfg(not(debug_assertions))]") == 1
    write_json("checks/independent-constant-checks.json", {"oracle": "Python unbounded integers / math.isqrt / IEEE754 f32 pack", "rust_execution": "not_run", "cases": cases})
    write_json("checks/static-review.json", {
        "production_base_identity": observations, "patch_reconstruction": reconstructed,
        "public_inherent_functions": functions, "source_test_functions": test_names,
        "active_test_functions_default_debug": 12, "active_test_functions_default_release": 12,
        "compile_fail_doctest_source_count": 1,
        "profile_assumption": "default overflow-checks track debug_assertions; custom overrides require a matching harness",
        "independent_constant_checks": len(cases), "rust_compilation": "not_run", "rust_tests": "not_run",
        "clippy": "not_run", "rustfmt": "not_run", "performance_acceptance": None,
    })
    print(json.dumps({"patch_reconstruction_paths": len(reconstructed), "production_base_files_unchanged": len(observations),
                      "independent_math_constant_checks": len(cases), "rust_source_test_functions": len(test_names),
                      "active_default_debug_and_release_each": 12, "rust_execution": "not_run"}, indent=2))


if __name__ == "__main__":
    main()
