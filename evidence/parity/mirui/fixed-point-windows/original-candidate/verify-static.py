"""Check inert proposal artifacts, never run Rust or upstream code."""

from pathlib import Path
import hashlib
import json
import re

OUT = Path(__file__).resolve().parent
ROOT = OUT.parents[2]
identity = json.loads((OUT / "source-identity.json").read_bytes())


def digest(raw):
    return hashlib.sha256(raw).hexdigest()


for entry in identity["selected_upstream"]:
    raw = (OUT / "reference/source" / entry["path"]).read_bytes()
    assert digest(raw) == entry["sha256_raw"], entry["path"]
    assert digest(raw.replace(b"\r\n", b"\n")) == entry["sha256_lf"], entry["path"]
for entry in identity["apex_base"]:
    base = (OUT / "base-source" / entry["path"]).read_bytes()
    assert digest(base) == entry["sha256_raw"], entry["path"]
    assert (ROOT / entry["path"]).read_bytes() == base, entry["path"]
for entry in identity["proposed"]:
    raw = (OUT / "proposed" / entry["path"]).read_bytes()
    assert digest(raw) == entry["sha256_raw"], entry["path"]

patch_raw = (OUT / "apex-fixed-point.patch").read_bytes()
assert digest(patch_raw) == identity["patch"]["sha256_raw"]
lines = patch_raw.decode().splitlines(keepends=True)
index = 0
rebuilt_paths = []
while index < len(lines):
    assert lines[index].startswith("--- "), lines[index]
    old_name = lines[index][4:].strip()
    index += 1
    assert lines[index].startswith("+++ b/"), lines[index]
    relative = lines[index][6:].strip()
    index += 1
    assert old_name in ["/dev/null", "a/" + relative], old_name
    original = [] if old_name == "/dev/null" else (OUT / "base-source" / relative).read_bytes().replace(b"\r\n", b"\n").decode().splitlines(keepends=True)
    rebuilt = []
    position = 0
    while index < len(lines) and lines[index].startswith("@@ "):
        hunk = re.fullmatch(r"@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@\n", lines[index])
        assert hunk, lines[index]
        old_start, old_count, new_start, new_count = [int(value) if value is not None else 1 for value in hunk.groups()]
        target = old_start - 1 if old_count else old_start
        rebuilt.extend(original[position:target])
        position = target
        index += 1
        before = []
        after = []
        while index < len(lines) and not lines[index].startswith(("--- ", "@@ ")):
            line = lines[index]
            assert line[0] in " +-", line
            if line[0] in " -":
                before.append(line[1:])
            if line[0] in " +":
                after.append(line[1:])
            index += 1
        assert len(before) == old_count, relative
        assert len(after) == new_count, relative
        assert original[position:position + old_count] == before, relative
        assert len(rebuilt) == new_start - 1, relative
        rebuilt.extend(after)
        position += old_count
    rebuilt.extend(original[position:])
    expected = (OUT / "proposed" / relative).read_bytes().replace(b"\r\n", b"\n").decode()
    assert "".join(rebuilt) == expected, relative
    rebuilt_paths.append(relative)
assert sorted(rebuilt_paths) == sorted(entry["path"] for entry in identity["proposed"])

source = (OUT / "reference/source/src/types/fixed.rs").read_text(encoding="utf-8")
anchors = [
    "pub struct Fixed(i32);",
    "pub const fn checked_ratio(numerator: i32, denominator: i32) -> Option<Self>",
    "Self(((i64::from(self.0) * i64::from(rhs.0)) >> FRAC_BITS) as i32)",
    "Self((((self.0 as i64) << FRAC_BITS) / (rhs.0 as i64)) as i32)",
    "let clamped = shifted.clamp(i32::MIN as i64, i32::MAX as i64) as i32;",
    "impl fmt::Display for Fixed",
]
for anchor in anchors:
    assert anchor in source, anchor
assert "Serialize" not in source and "Deserialize" not in source
macro = (OUT / "reference/source/mirui-macros/src/native_attr.rs").read_text(encoding="utf-8")
assert "for (cond, trap) in &c.checks" in macro
assert "return Err(__A::trap(#p::NativeTrap::#trap));" in macro
getter = (OUT / "studied-source/crates/apex-macros/src/bean.rs").read_text(encoding="utf-8")
assert "pub fn #method_ident(&self) -> &#ty" in getter
tests = (OUT / "proposed/crates/apex-core/tests/fixed_point.rs").read_text(encoding="utf-8")
assert "let operations: [fn() -> Fixed; 7]" in tests
assert "assert_eq!(*edge.x()," in tests

# Independent integer calculations of selected hand-written expectations.
# These do not execute either implementation or simulate a Rust test pass.
def signed32(value):
    value &= (1 << 32) - 1
    return value if value < 1 << 31 else value - (1 << 32)


expectations = {
    "negative_lsb_times_half": ((-1 * 128) >> 8, -1),
    "max_times_max_narrowing": (signed32(((2**31 - 1) ** 2) >> 8), -16_777_216),
    "min_divided_by_negative_lsb_narrowing": (signed32((-(2**31) * 256) // -1), 0),
    "negative_half_rounds_up": ((-128 + 128) & ~255, 0),
    "negative_one_and_half_rounds_up": ((-384 + 128) & ~255, -256),
    "largest_coordinate_in_f64": ((2**31 - 1) / 256, 8_388_607.996_093_75),
}
for label, (calculated, expected) in expectations.items():
    assert calculated == expected, label

result = {
    "status": "passed_static_artifact_check_only",
    "rebuilt_patch_paths": rebuilt_paths,
    "reference_anchors_verified": anchors,
    "independent_hand_calculations": {label: pair[0] for label, pair in expectations.items()},
    "test_function_count_including_two_mutually_exclusive_profiles": len(re.findall(r"^fn \w+\(", tests, re.MULTILINE)),
    "production_base_matches_frozen_raw_bytes": True,
    "rust_syntax_typecheck_lint": "not_run",
    "rust_tests": "not_run",
    "upstream_code_executed": False,
    "feature_coverage": "not_verified",
    "performance_acceptance": None,
}
destination = OUT / "checks/static-002"
destination.mkdir(parents=True, exist_ok=True)
(destination / "result.json").write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
print(json.dumps(result))
