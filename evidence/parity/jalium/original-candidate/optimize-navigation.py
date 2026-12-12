"""Preserve first scanner/input identity and apply equivalent local linear navigation."""
from hashlib import sha256
import json
from pathlib import Path
import ast

OUT = Path(__file__).resolve().parent
old_cpp = (OUT / "cpp-navigation.py").read_bytes()
old_input = (OUT / "repository-audit-inputs.json").read_bytes()
old_script = (OUT / "audit-jalium.py").read_bytes()
assert sha256(old_cpp).hexdigest() == "e081475521a8e58c43c97a843991ad7d5de0cf49675b4ddec03a612a3e7ce31f"
assert sha256(old_script).hexdigest() == "026d173350f25bb9a70310925f361f8c81ba6eded6f563f3e91d5642eb2edd4f"
for name, raw in (("cpp-navigation-first.py", old_cpp), ("repository-audit-inputs-first.json", old_input), ("audit-jalium-first.py", old_script)):
    destination = OUT / "historical-scripts" / name
    assert not destination.exists()
    destination.parent.mkdir(exist_ok=True)
    destination.write_bytes(raw)
text = old_cpp.decode()
text = text.replace("import re\n", "import re\nfrom bisect import bisect_right\n\nRAW_CPP_STRING = re.compile(r'(?:u8|u|U|L)?R\"([^ ()\\\\\\t\\r\\n]{0,16})\\(')\n")
old = "elif match := re.match(r'(?:u8|u|U|L)?R\"([^ ()\\\\\\t\\r\\n]{0,16})\\(', text[cursor:]):"
assert old in text
text = text.replace(old, "elif match := RAW_CPP_STRING.match(text, cursor):")
text = text.replace("finish = text.find(marker, cursor + match.end())", "finish = text.find(marker, match.end())")
old = '''def located(text, matches):
    for offset, kind, name in sorted(set(matches)):
        line = text.count("\\n", 0, offset) + 1
        snippet = text.splitlines()[line - 1].strip()
        yield line, kind, name, "review_unresolved", snippet'''
new = '''def located(text, matches):
    lines = text.splitlines()
    newline_positions = [match.start() for match in re.finditer("\\n", text)]
    for offset, kind, name in sorted(set(matches)):
        line = bisect_right(newline_positions, offset - 1) + 1
        snippet = lines[line - 1].strip()
        yield line, kind, name, "review_unresolved", snippet'''
assert old in text
text = text.replace(old, new)
ast.parse(text)
updated = text.encode()
inputs = json.loads(old_input)
inputs["cpp_navigation_sha256"] = sha256(updated).hexdigest()
new_input = (json.dumps(inputs, indent=2) + "\n").encode()
script = old_script.decode().replace(sha256(old_input).hexdigest(), sha256(new_input).hexdigest())
assert script != old_script.decode()
ast.parse(script)
(OUT / "cpp-navigation.py").write_bytes(updated)
(OUT / "repository-audit-inputs.json").write_bytes(new_input)
(OUT / "audit-jalium.py").write_bytes(script.encode())
record = {"old_cpp_navigation_sha256": sha256(old_cpp).hexdigest(), "new_cpp_navigation_sha256": sha256(updated).hexdigest(),
    "old_audit_script_sha256": sha256(old_script).hexdigest(), "new_audit_script_sha256": sha256(script.encode()).hexdigest(),
    "old_input_sha256": sha256(old_input).hexdigest(), "new_input_sha256": sha256(new_input).hexdigest(),
    "change": "same raw-string regex matched at pos without substring copy; source splitlines/newline indices cached per located call",
    "all_raw_source_files_retained": True, "function_denominator": "not_established", "full_parity": "not_verified"}
(OUT / "navigation-optimization.json").write_bytes((json.dumps(record, indent=2) + "\n").encode())
print(json.dumps(record, indent=2))
