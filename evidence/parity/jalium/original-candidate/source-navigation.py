"""Conservative C#/JALXAML/XML source locators; never compiler or public API acceptance."""
import re
import xml.etree.ElementTree as ET


def mask_csharp(text):
    result, index, length = list(text), 0, len(text)
    while index < length:
        start = index
        if text.startswith("//", index):
            end = text.find("\n", index + 2)
            end = length if end < 0 else end
        elif text.startswith("/*", index):
            end = text.find("*/", index + 2)
            end = length if end < 0 else end + 2
        elif text[index] in ('"', "'"):
            quote = text[index]
            run = 1
            while quote == '"' and index + run < length and text[index + run] == quote:
                run += 1
            if quote == '"' and run >= 3:
                end = text.find(quote * run, index + run)
                end = length if end < 0 else end + run
            else:
                verbatim = quote == '"' and index > 0 and text[index - 1] == "@"
                end = index + 1
                while end < length:
                    if text[end] == quote:
                        if verbatim and end + 1 < length and text[end + 1] == quote:
                            end += 2
                            continue
                        end += 1
                        break
                    if not verbatim and text[end] == "\\":
                        end += 2
                    else:
                        end += 1
        else:
            index += 1
            continue
        for cursor in range(start, min(end, length)):
            if result[cursor] not in "\r\n":
                result[cursor] = " "
        index = end
    return "".join(result)


def csharp_candidates(text):
    masked = mask_csharp(text)
    original_lines, lines = text.splitlines(), masked.splitlines()
    rows = []
    for number, line in enumerate(lines, 1):
        prefix = re.match(r"\s*(?:(?:\[[^\]]*\])\s*)*((?:(?:public|protected|internal|private|static|abstract|sealed|partial|readonly|ref|unsafe|new|virtual|override|async|extern|required|volatile)\s+)+)(.+)", line)
        if not prefix:
            continue
        modifiers, body = prefix[1].strip().split(), prefix[2].strip()
        visibility = "+".join(x for x in modifiers if x in ("public", "protected", "internal", "private")) or "unresolved"
        declared = re.match(r"(class|interface|enum|struct|record(?:\s+(?:class|struct))?)\s+([A-Za-z_]\w*)", body)
        if declared:
            kind, name = "csharp-" + declared[1].replace(" ", "-"), declared[2]
        else:
            declared = re.search(r"\b(operator\s*[^\s(]+|[A-Za-z_]\w*)(?:<[^;{}()]+>)?\s*\(", body)
            if declared:
                kind, name = "csharp-callable-source", declared[1]
            else:
                declared = re.search(r"\b([A-Za-z_]\w*)\s*(?:\{|=>|=|;)", body)
                if not declared:
                    continue
                kind = "csharp-event-source" if body.startswith("event ") else "csharp-property-or-field-source"
                name = declared[1]
        rows.append((number, kind, name, visibility + ";scope_and_reachability_unresolved", original_lines[number - 1].strip()))
    return rows


def xml_navigation(raw):
    text = raw.decode("utf-8-sig")
    assert "<!DOCTYPE" not in text.upper() and "<!ENTITY" not in text.upper(), "do not expand XML entities or DTD"
    root = ET.fromstring(raw)
    return {"root_tag": root.tag, "elements": [{"tag": node.tag, "attributes": dict(sorted(node.attrib.items())),
        "text_original": node.text, "tail_original": node.tail} for node in root.iter()],
        "xml_only_conditions_properties_imports_targets_never_evaluated": True}


def jalxaml_navigation(text):
    return {"tags_original": [{"line": n, "original": line.strip()} for n, line in enumerate(text.splitlines(), 1)
        if re.search(r"</?[A-Za-z_][\w.:-]*(?:\s|/?>)", line)],
        "razor_or_directive_original": [{"line": n, "original": line.strip()} for n, line in enumerate(text.splitlines(), 1)
            if re.search(r"@|x:Class|Binding|Resource|Template", line)],
        "xaml_razor_parser_generator_runtime_executed": False, "source_navigation_not_reconstructed_visual_tree": True}


def self_check():
    fixture = '''// public class Hidden {}
public partial class Visible<T> {
    private string s = @" public class Fake {} ";
    public string Raw => """public class RawFake {}""";
    public event Action Changed;
    protected internal int Value { get; set; }
    public void Run(string message = "public void Fake()") {}
}
'''
    rows = csharp_candidates(fixture)
    assert {row[2] for row in rows} == {"Visible", "s", "Raw", "Changed", "Value", "Run"}
    assert [row[0] for row in rows] == [2, 3, 4, 5, 6, 7]
    assert xml_navigation(b'<Project><ItemGroup Condition="a"><PackageReference Include="b" Version="1" /></ItemGroup></Project>')["elements"][1]["attributes"] == {"Condition": "a"}
    assert jalxaml_navigation('<Window x:Class="A">\n@if (true) {\n<TextBlock />\n}')['xaml_razor_parser_generator_runtime_executed'] is False
