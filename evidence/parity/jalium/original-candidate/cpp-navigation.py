"""Conservative C++/Qt/QML source navigation; never a public API denominator.

No compiler, moc, rcc, uic, shiboken, QML engine, macro or upstream code runs.
Visibility, inheritance, templates, preprocessor conditions and binding
reachability are intentionally unresolved. Every output is a lexical hint.
"""
import re
from bisect import bisect_right

RAW_CPP_STRING = re.compile(r'(?:u8|u|U|L)?R"([^ ()\\\t\r\n]{0,16})\(')
import xml.etree.ElementTree as ET


def mask_cpp(text):
    output, cursor = list(text), 0
    while cursor < len(text):
        end = None
        if text.startswith("//", cursor):
            end = text.find("\n", cursor)
            if end < 0:
                end = len(text)
        elif text.startswith("/*", cursor):
            finish = text.find("*/", cursor + 2)
            end = finish + 2 if finish >= 0 else len(text)
        elif match := RAW_CPP_STRING.match(text, cursor):
            marker = ")" + match[1] + '"'
            finish = text.find(marker, match.end())
            end = finish + len(marker) if finish >= 0 else len(text)
        elif text[cursor] in "\"'`":
            quote, finish = text[cursor], cursor + 1
            while finish < len(text):
                if text[finish] == "\\":
                    finish += 2
                elif text[finish] == quote:
                    end = finish + 1
                    break
                else:
                    finish += 1
            if end is None:
                end = len(text)
        if end is None:
            cursor += 1
        else:
            for index in range(cursor, min(end, len(text))):
                if text[index] not in "\r\n":
                    output[index] = " "
            cursor = end
    return "".join(output)


def located(text, matches):
    lines = text.splitlines()
    newline_positions = [match.start() for match in re.finditer("\n", text)]
    for offset, kind, name in sorted(set(matches)):
        line = bisect_right(newline_positions, offset - 1) + 1
        snippet = lines[line - 1].strip()
        yield line, kind, name, "review_unresolved", snippet


def cpp_candidates(text):
    masked, rows = mask_cpp(text), []
    patterns = [
        (r"(?<!enum )\b(class|struct)\s+(?:[A-Z_][A-Z_0-9]*\s+)?([A-Za-z_]\w*)", "cpp-type-source", 2),
        (r"\benum\s+(?:class\s+|struct\s+)?([A-Za-z_]\w*)", "cpp-enum-source", 1),
        (r"\bnamespace\s+([A-Za-z_]\w*(?:::[A-Za-z_]\w*)*)", "cpp-namespace-source", 1),
        (r"^[ \t]*using\s+([A-Za-z_]\w*)\s*=", "cpp-alias-source", 1),
        (r"^[ \t]*(?:public|protected|private)\s*(?:slots\s*)?:", "cpp-visibility-marker", 0),
        (r"^[ \t]*(?:signals|Q_SIGNALS|Q_SLOTS)\s*:", "qt-signal-slot-marker", 0),
        (r"\b(Q_OBJECT|Q_GADGET|Q_PROPERTY|Q_INVOKABLE|Q_ENUM|Q_FLAG|Q_DECLARE_METATYPE|QML_ELEMENT|QML_NAMED_ELEMENT|QML_SINGLETON)\b", "qt-meta-object-source", 1),
        (r"^[ \t]*#\s*define\s+([A-Za-z_]\w*)", "cpp-preprocessor-definition-source", 1),
        (r"^[ \t]*(?:template\s*<[^\n]+>\s*)?(?:[\w:*&<>~,\[\]]+[ \t]+)+(?P<name>[A-Za-z_]\w*(?:::[~A-Za-z_]\w*)*)\s*\([^;{}\n]*\)\s*(?:(?:const|noexcept|override|final)\s*)*(?:[;{]|$)", "cpp-callable-source", "name"),
    ]
    for pattern, kind, group in patterns:
        for match in re.finditer(pattern, masked, re.M):
            rows.append((match.start(), kind, match[group].strip()))
    return list(located(text, rows))


def qml_candidates(text):
    masked, rows = mask_cpp(text), []
    for match in re.finditer(r"^[ \t]*(?:(?:readonly|required|default)\s+)*property\s+([^\s:]+)\s+([A-Za-z_]\w*)\s*:", masked, re.M):
        rows.append((match.start(), "qml-property-source", match[2]))
    for match in re.finditer(r"^[ \t]*(signal|function)\s+([A-Za-z_]\w*)\s*\(", masked, re.M):
        rows.append((match.start(), "qml-" + match[1] + "-source", match[2]))
    for match in re.finditer(r"^[ \t]*(?:component\s+([A-Za-z_]\w*)\s*:|([A-Za-z_]\w*(?:\.[A-Za-z_]\w*)*)\s*\{)", masked, re.M):
        rows.append((match.start(), "qml-object-source", match[1] or match[2]))
    return list(located(text, rows))


def script_candidates(text, suffix):
    rows, masked = [], mask_cpp(text)
    if suffix in (".js", ".mjs", ".ts", ".tsx"):
        for match in re.finditer(r"^[ \t]*export\s+(?:default\s+)?(?:declare\s+)?(?:async\s+)?(const|let|var|function|class|interface|type|enum)\s+([A-Za-z_$][\w$]*)", masked, re.M):
            rows.append((match.start(), "js-export-" + match[1] + "-source", match[2]))
    elif suffix == ".py":
        # Python triple strings and scopes are not parsed; this is navigation only.
        for match in re.finditer(r"^[ \t]*(?:async\s+)?(class|def)\s+([A-Za-z_]\w*)", text, re.M):
            rows.append((match.start(), "python-" + match[1] + "-source", match[2]))
    return list(located(text, rows))


def qt_xml(path, raw):
    """Recognize Qt translation/designer/resource/binding XML without a QML engine."""
    if not path.endswith((".ts", ".ui", ".qrc", ".xml")):
        return None
    # A .ts source can be TypeScript; only an actual Qt <TS> document changes its classification.
    if raw.startswith((b"\xff\xfe", b"\xfe\xff")):
        source_text = raw.decode("utf-16", errors="strict")
    else:
        source_text = raw.decode("utf-8-sig", errors="strict")
    candidate = source_text.lstrip(" \r\n\t")
    if path.endswith(".ts") and not candidate.startswith(("<?xml", "<TS", "<!DOCTYPE TS")):
        return None
    # ElementTree never fetches external resources; reject entity definitions rather than expanding them.
    assert "<!ENTITY" not in source_text.upper(), "XML entity declaration is not accepted"
    try:
        root = ET.fromstring(raw)
    except ET.ParseError:
        if path.endswith(".ts"):
            raise
        return {"kind": "unparsed_xml_source", "path": path}
    tag = root.tag.rsplit("}", 1)[-1]
    kinds = {"TS": "qt_translation", "ui": "qt_designer", "RCC": "qt_resource", "typesystem": "shiboken_typesystem"}
    nodes = [{"tag": node.tag, "attributes": dict(sorted(node.attrib.items()))}
        for node in root.iter() if node.tag.rsplit("}", 1)[-1] in ("context", "message", "class", "widget", "layout", "qresource", "file", "object-type", "value-type", "namespace-type", "enum-type", "function", "primitive-type")]
    return {"kind": kinds.get(tag, "xml_source"), "root_tag": tag, "root_attributes": dict(sorted(root.attrib.items())),
        "selected_node_navigation": nodes, "translation_message_count": sum(node.tag == "message" for node in root.iter()),
        "public_api_or_behavior_not_inferred": True}


def cmake_commands(text):
    # Original command snippets retained; CMake control flow, variables and include/macro expansion are not evaluated.
    lines, result = text.splitlines(), []
    for n, line in enumerate(lines, 1):
        if match := re.match(r"\s*([A-Za-z_]\w*)\s*\(", line):
            name = match[1].lower()
            if name in ("cmake_minimum_required", "project", "option", "find_package", "add_library", "add_executable", "qt_add_library", "qt_add_executable", "qt_add_qml_module", "qt_add_resources", "qt_add_translations", "target_link_libraries", "target_compile_definitions", "target_sources", "add_subdirectory", "include", "install", "configure_file", "add_custom_command", "add_custom_target", "set", "if", "elseif"):
                result.append({"line": n, "command": name, "original_snippet": "\n".join(lines[n - 1:min(n + 7, len(lines))]), "unresolved": True})
    return result


def self_check():
    text = 'class FLUENT_EXPORT Public {};\nconst char *raw=R"mark(class Hidden {})mark";\n// class Fake {}\n'
    assert len(mask_cpp(text)) == len(text)
    assert [row[2] for row in cpp_candidates(text) if row[1] == "cpp-type-source"] == ["Public"]
    qml = 'Item {\n property int count: 0\n signal changed(int n)\n function activate() {}\n // signal hidden()\n}'
    assert [row[2] for row in qml_candidates(qml) if row[1] in ("qml-property-source", "qml-signal-source", "qml-function-source")] == ["count", "changed", "activate"]
    assert qt_xml("a.ts", b'<TS version="2.1" language="zh_CN"><context><name>Button</name><message><source>Go</source></message></context></TS>')["kind"] == "qt_translation"
    assert qt_xml("a.ts", b'export function Go() {}') is None
    assert qt_xml("a.ui", b'<ui version="4.0"><class>Window</class><widget name="a"/></ui>')["kind"] == "qt_designer"
    assert qt_xml("a.ts", '<TS version="2.1"><context/></TS>'.encode("utf-16"))["kind"] == "qt_translation"
    assert qt_xml("a.ts", b'<?xml version="1.0"?><metadata/>')["kind"] == "xml_source"
    try:
        qt_xml("a.ts", '<!DOCTYPE TS [<!ENTITY e "expanded">]><TS>&e;</TS>'.encode("utf-16"))
    except AssertionError:
        pass
    else:
        raise AssertionError("UTF-16 XML entity declaration was accepted")
