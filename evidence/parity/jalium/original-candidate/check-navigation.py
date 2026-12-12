"""Small independent old/new lexical equivalence and boundary fixtures; no upstream."""
import importlib.util
import json
from pathlib import Path
import sys

sys.dont_write_bytecode = True
OUT = Path(__file__).resolve().parent


def module(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    assert spec and spec.loader
    result = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(result)
    return result


old = module("original_cpp_navigation", OUT / "historical-scripts/cpp-navigation-first.py")
new = module("linear_cpp_navigation", OUT / "cpp-navigation.py")
csharp = module("jalium_csharp_navigation", OUT / "source-navigation.py")
old.self_check()
new.self_check()
csharp.self_check()
fixtures = [
    'class Visible {};\n// class Hidden {};\nstruct Pair {};\n',
    'const char *v = R"TAG(class Hidden {}\nnamespace Lost {})TAG";\nclass Visible {};\n',
    'auto v = u8R"(struct Hidden {} )";\nnamespace One::Two { class Visible {}; }',
    '/* class Hidden {}; */\nstruct Visible {};\nconst char *escaped="\\\"class Hidden {}";\n',
    'enum class State { Ready };\nusing Alias = State;\n#define ENABLED 1\n',
    'class Public {\npublic:\n void run(int n) const;\n};\n',
    '\u03a9\nclass Visible {};\r\nnamespace Tail {}\r\n',
    'const char *v=R"bad(unfinished class Hidden {};\n',
    '\n\nnamespace Leading {}\n\nclass Last {};',
]
for fixture in fixtures:
    assert old.mask_cpp(fixture) == new.mask_cpp(fixture)
    assert old.cpp_candidates(fixture) == new.cpp_candidates(fixture)
    assert old.qml_candidates(fixture) == new.qml_candidates(fixture)
    for suffix in (".js", ".py"):
        assert old.script_candidates(fixture, suffix) == new.script_candidates(fixture, suffix)
locations = '\nA\r\nB\n'
assert list(old.located(locations, [(0, "k", "a"), (1, "k", "b"), (4, "k", "c")])) == list(new.located(locations, [(0, "k", "a"), (1, "k", "b"), (4, "k", "c")]))
for forbidden in (b'<!DOCTYPE Project><Project/>', b'<!DOCTYPE Project [<!ENTITY a "b">]><Project/>'):
    try:
        csharp.xml_navigation(forbidden)
    except AssertionError:
        pass
    else:
        raise AssertionError("XML external/entity declaration was accepted")
print(json.dumps({"old_new_cpp_qml_script_equivalence_fixtures": len(fixtures), "newline_offset_fixture": 1,
    "xml_rejection_fixtures": 2, "module_self_checks": 3, "status": "pure_fixture_equivalence_passed_not_upstream_or_functional_parity"}, indent=2))
