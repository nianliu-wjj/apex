"""Read verified npm tarballs; inventory public UI entries without running JavaScript.

Only Python's standard library is used. --write updates this audit's evidence;
the default verifies that the checked-in evidence matches the complete bytes.
Export parsing targets the frozen packages' emitted ESM/declaration entry format,
not arbitrary JavaScript. Unexpected entry export syntax fails the audit.
"""

import argparse
import base64
from collections import Counter
from functools import lru_cache
from hashlib import sha1, sha256, sha512
from io import BytesIO
import json
from pathlib import Path, PurePosixPath
import posixpath
import re
import tarfile

ROOT = Path(__file__).resolve().parents[1]
EVIDENCE = ROOT / "evidence/parity/component-catalog"
FROZEN = ROOT / "target/reference/latest-2026-12-11/ecosystem"
VERSIONS = {"element-plus": "2.14.9", "naive-ui": "2.45.3"}
IDENT = r"[$A-Za-z_][$\w]*"
CONTRACTS = {
    "props": r"\b(?:\w*[Pp]rops|defineProps|ExtractPropTypes|PropType)\b",
    "events": r"\b(?:\w*[Ee]mits|emit|on[A-Z]\w*)\b|update:[\w-]+",
    "slots": r"\b(?:\w*[Ss]lots|SlotsType|renderSlot|slots|scopedSlots)\b",
    "model": r"\b(?:modelValue|defaultValue|value|checked|selected|show|expanded|onUpdate\w*)\b|update:[\w-]+",
    "a11y": r"aria-[\w-]+|\b(?:role|tabindex|tabIndex|keydown|onKeydown|focus|onFocus|disabled)\b",
}
SERVICES = {"ElMessage", "ElMessageBox", "ElNotification", "ElLoading", "ElLoadingService", "createDiscreteApi"}
DIRECTIVES = {"ElInfiniteScroll", "ElLoadingDirective", "ElPopoverDirective", "ClickOutside", "TrapFocus", "Mousewheel", "vRepeatClick", "vLoading"}
VIRTUAL_COMPONENTS = {"DynamicSizeGrid", "DynamicSizeList", "FixedSizeGrid", "FixedSizeList"}
INTERNAL_COMPONENTS = {"ElFocusTrap", "ElOnlyChild", "ElRovingFocusGroup", "ElRovingFocusItem", "CommonPicker", "TimePickPanel"}
NATIVE_KINDS = {"component", "component-alias", "internal-component/public-subpath", "internal-component-alias/public-subpath", "directive", "directive-alias", "composable", "service/plugin"}


def masked(text):
    """Blank comments/strings while preserving byte-character offsets and lines."""
    chars = list(text)
    index = 0
    while index < len(text):
        end = index
        if text.startswith("//", index):
            end = text.find("\n", index)
            if end < 0:
                end = len(text)
        elif text.startswith("/*", index):
            end = text.find("*/", index + 2)
            assert end >= 0, "unterminated comment"
            end += 2
        elif text[index] == "/" and (not text[:index].rstrip() or text[:index].rstrip()[-1] in "=(:,[!&|?{};" or re.search(r"\b(?:return|case|throw)\s*$", text[:index])):
            # Frozen sources contain regex literals with quote characters.
            # Distinguish expression-leading regex from ordinary division.
            end, in_class, closed = index + 1, False, False
            while end < len(text):
                if text[end] == "\\":
                    end += 2
                elif text[end] == "[":
                    in_class, end = True, end + 1
                elif text[end] == "]":
                    in_class, end = False, end + 1
                elif text[end] == "/" and not in_class:
                    end += 1
                    while end < len(text) and text[end].isalpha():
                        end += 1
                    closed = True
                    break
                else:
                    end += 1
            assert closed, "unterminated regular expression"
        elif text[index] in "'\"`":
            quote = text[index]
            end = index + 1
            closed = False
            while end < len(text):
                if text[end] == "\\":
                    end += 2
                elif text[end] == quote:
                    end += 1
                    closed = True
                    break
                else:
                    end += 1
            assert closed, "unterminated string"
        if end > index:
            for offset in range(index, end):
                if chars[offset] not in "\r\n":
                    chars[offset] = " "
            index = end
        else:
            index += 1
    return "".join(chars)


def specs(text):
    for token in text.split(","):
        token = token.strip()
        if not token:
            continue
        type_only = token.startswith("type ")
        if type_only:
            token = token[5:].strip()
        pair = re.split(r"\s+as\s+", token)
        assert len(pair) <= 2 and all(re.fullmatch(IDENT + r"|default", item) for item in pair), token
        yield pair[0], pair[-1], type_only


def parse_entry(text):
    mask = masked(text)
    imports, declarations, stars, handled = {}, {}, [], set()
    for match in re.finditer(r"(?m)^import\s+(.+?)\s+from\s+['\"]([^'\"]+)['\"];?", text):
        if not mask[match.start():].startswith("import"):
            continue
        clause, module = match.groups()
        clause = clause.removeprefix("type ").strip()
        brace = re.search(r"\{([^}]+)\}", clause)
        if brace:
            for imported, local, _ in specs(brace[1]):
                imports[local] = (module, imported)
        prefix = clause.split("{")[0].rstrip(" ,")
        if prefix and not prefix.startswith("*"):
            assert re.fullmatch(IDENT, prefix), clause
            imports[prefix] = (module, "default")
        namespace = re.search(r"\*\s+as\s+(" + IDENT + ")", clause)
        if namespace:
            imports[namespace[1]] = (module, "*")
    for match in re.finditer(r"(?m)^export\s*\{([^}]+)\}\s*(?:from\s*['\"]([^'\"]+)['\"])?\s*;?", text):
        if not mask[match.start():].startswith("export"):
            continue
        handled.add(match.start())
        for local, name, type_only in specs(match[1]):
            declarations[name] = (local, match[2], type_only)
    for match in re.finditer(r"(?m)^export\s+(type\s+)?\*(?:\s+as\s+(" + IDENT + r"))?\s+from\s+['\"]([^'\"]+)['\"];?", text):
        if not mask[match.start():].startswith("export"):
            continue
        handled.add(match.start())
        if match[2]:
            declarations[match[2]] = ("*", match[3], bool(match[1]))
        else:
            stars.append((match[3], bool(match[1])))
    for match in re.finditer(r"(?m)^export\s+(?:declare\s+)?(?:abstract\s+)?(const|let|var|function|class|interface|type|enum)\s+(" + IDENT + ")", text):
        if not mask[match.start():].startswith("export"):
            continue
        handled.add(match.start())
        declarations[match[2]] = (match[2], None, match[1] in ("interface", "type"))
    for match in re.finditer(r"(?m)^export\s+default\s+(" + IDENT + ")", text):
        if not mask[match.start():].startswith("export"):
            continue
        handled.add(match.start())
        declarations["default"] = (match[1], None, False)
    expected = {match.start() for match in re.finditer(r"(?m)^export\b", mask)}
    assert handled == expected, f"unsupported export statements at {sorted(expected - handled)}"
    return imports, declarations, stars


def self_test():
    imports, exports, stars = parse_entry('import Main, { a as b } from "./a.mjs";\nexport { b as Bee, Main as default };\nexport type * from "./types.js";\n')
    assert imports == {"b": ("./a.mjs", "a"), "Main": ("./a.mjs", "default")}
    assert exports == {"Bee": ("b", None, False), "default": ("Main", None, False)}
    assert stars == [("./types.js", True)]
    assert specs("type Foo as Bar, value").__next__() == ("Foo", "Bar", True)
    assert parse_entry('const x = `\nexport nonsense\n`;\n// export nonsense\nexport { x };')[1] == {"x": ("x", None, False)}
    assert parse_entry('const x = value.match(/class="([^\"]+)"/);\nexport { x };')[1] == {"x": ("x", None, False)}
    try:
        parse_entry("export = value;")
    except AssertionError:
        pass
    else:
        raise AssertionError("unknown export syntax did not fail")
    try:
        masked("const x = 'unterminated")
    except AssertionError:
        pass
    else:
        raise AssertionError("unterminated string did not fail")
    alias_rows = [dict(runtime=True, kind="component", entry="index.mjs", export=name, source_path="component.mjs", source_local="value") for name in ("NEl", "NElement")]
    classify_aliases(alias_rows)
    assert alias_rows[0]["kind"] == "component-alias" and alias_rows[0]["alias_of"] == "NElement"
    assert alias_rows[1]["kind"] == "component" and alias_rows[1]["alias_of"] is None


class Package:
    def __init__(self, artifact, metadata):
        self.name = artifact["package"]
        self.version = VERSIONS[self.name]
        assert artifact["version"] == metadata["version"] == self.version
        blob = (ROOT / artifact["artifact_path"]).read_bytes()
        assert len(blob) == artifact["bytes"], f"truncated/extra archive bytes: {self.name}"
        assert sha256(blob).hexdigest() == artifact["sha256"]
        assert sha1(blob).hexdigest() == metadata["shasum"]
        assert "sha512-" + base64.b64encode(sha512(blob).digest()).decode() == metadata["integrity"]
        registry_bytes = (ROOT / Path(metadata["metadata_path"])).read_bytes()
        assert sha256(registry_bytes).hexdigest() == metadata["metadata_sha256"]
        registry = json.loads(registry_bytes)
        assert registry["dist-tags"]["latest"] == metadata["registry_latest_tag"] == self.version
        assert registry["time"][self.version] == metadata["published_at"]
        assert registry["versions"][self.version]["dist"]["integrity"] == metadata["integrity"]
        self.archive = tarfile.open(fileobj=BytesIO(blob), mode="r:gz")
        self.members = {}
        for member in self.archive.getmembers():
            path = PurePosixPath(member.name)
            assert not path.is_absolute() and ".." not in path.parts and path.parts[0] == "package"
            assert member.isfile() or member.isdir(), f"unexpected link/special file: {member.name}"
            if member.isfile():
                assert member.name not in self.members, f"duplicate tar member: {member.name}"
                self.members[member.name] = member
        manifest = json.loads(self.read("package/package.json"))
        assert manifest["name"] == self.name and manifest["version"] == self.version
        assert manifest.get("types", manifest.get("typings")) == "es/index.d.ts"
        self.verification = {key: artifact[key] for key in ("package", "version", "bytes", "sha256", "artifact_path")}
        self.verification.update(integrity=metadata["integrity"], published_at=metadata["published_at"], manifest_sha256=sha256(self.read("package/package.json")).hexdigest(), package_exports=manifest.get("exports"), complete_archive_verified=True)

    @lru_cache(maxsize=None)
    def read(self, path):
        assert path in self.members, f"missing member {self.name}:{path}"
        content = self.archive.extractfile(self.members[path]).read()
        assert len(content) == self.members[path].size, path
        return content

    def resolve(self, parent, target):
        if not target.startswith("."):
            return None
        path = posixpath.normpath(posixpath.join(posixpath.dirname(parent), target))
        if parent.endswith(".d.ts"):
            path = re.sub(r"\.(?:m?js)$", ".d.ts", path)
        candidates = (path, path + (".d.ts" if parent.endswith(".d.ts") else ".mjs"), path + "/index.d.ts", path + "/index.mjs")
        found = next((item for item in candidates if item in self.members), None)
        assert found, f"missing relative import {self.name}:{parent} -> {target}"
        return found

    @lru_cache(maxsize=None)
    def parsed(self, path):
        try:
            imports, exports, stars = parse_entry(self.read(path).decode("utf-8"))
        except AssertionError as error:
            raise AssertionError(f"{self.name}:{path}: {error}") from error
        for target, type_only in stars:
            other = self.resolve(path, target)
            assert other, target
            for name, (local, source, is_type) in self.parsed(other)[1].items():
                if name == "default":
                    continue
                incoming = (local, other if source is None else self.resolve(other, source), type_only or is_type)
                assert name not in exports or exports[name] == incoming, f"ambiguous star export {path}:{name}"
                exports[name] = incoming
        return imports, exports

    def origin(self, path, name, seen=()):
        if (path, name) in seen or name == "*":
            return path, name
        seen = (*seen, (path, name))
        imports, exports = self.parsed(path)
        local, target, _ = exports.get(name, (name, None, False))
        if target:
            target_path = target if target.startswith("package/") else self.resolve(path, target)
            return self.origin(target_path, local, seen) if target_path else (path, local)
        if local in imports:
            target, imported = imports[local]
            target_path = self.resolve(path, target)
            return self.origin(target_path, imported, seen) if target_path else (path, local)
        # The published Element Plus installer wrappers refer to raw Vue components.
        text = self.read(path).decode("utf-8")
        declaration = re.search(r"\b(?:const|let|var)\s+" + re.escape(local) + r"\b[^=;]*[=:]([^;]+);", text)
        if declaration:
            expression = declaration[1].strip()
            # Follow installer wrappers and direct aliases, never a component's
            # defineComponent body: its props/hook imports are not the component.
            identifiers = []
            if re.fullmatch(IDENT, expression):
                identifiers = [expression]
            elif re.match(r"with(?:Install|NoopInstall|InstallFunction|InstallDirective)\s*\(", expression):
                identifiers = re.findall(IDENT, expression)
            elif re.match(r"SFCWithInstall\b", expression):
                identifiers = re.findall(r"\btypeof\s+(" + IDENT + ")", expression)
            for identifier in identifiers:
                if identifier in imports:
                    target, imported = imports[identifier]
                    target_path = self.resolve(path, target)
                    if target_path and "/src/" in target_path and family(target_path, self.name) == family(path, self.name):
                        return self.origin(target_path, imported, seen)
        return path, local

    def entries(self):
        if self.name == "element-plus":
            pattern = r"package/es/(?:components|hooks|directives)/[^/]+/index\.(?:mjs|d\.ts)"
        else:
            pattern = r"package/es/(?:[^_/][^/]*|_directives/[^/]+)/index\.(?:mjs|d\.ts)"
        return sorted({"package/es/index.mjs", "package/es/index.d.ts"} | {path for path in self.members if re.fullmatch(pattern, path)})


def family(path, package):
    pattern = r"package/es/(?:components|hooks|directives)/([^/]+)" if package == "element-plus" else r"package/es/([^/]+)"
    match = re.match(pattern, path)
    return re.sub(r"[^a-z0-9]", "", match[1].lower()) if match else "root"


def kind(name, path, runtime, package):
    if not runtime:
        return "type/declaration"
    if name in SERVICES:
        return "service/plugin"
    if name in DIRECTIVES or "/directives/" in path or "/_directives/" in path:
        return "directive"
    if name in INTERNAL_COMPONENTS:
        return "internal-component/public-subpath"
    if name in VIRTUAL_COMPONENTS or (package == "element-plus" and re.fullmatch(r"El[A-Z]\w*", name)) or (package == "naive-ui" and re.fullmatch(r"N[A-Za-z0-9]\w*", name)):
        return "component"
    if re.match(r"use[A-Z]", name) and not re.search(r"(?:Props|Emits|Defaults)$", name) or "Composable" in name:
        return "composable"
    if name == "default":
        return "default-alias"
    if "/_internal/" in path or "/_utils/" in path or "/utils/" in path:
        return "internal-tool/public-helper"
    if "/styles/" in path or "/_styles/" in path or "/locales/" in path or "/locale/" in path:
        return "theme/locale-helper"
    return "public-helper"


def classify_aliases(rows):
    """Retain every export but identify aliases by resolved runtime identity."""
    identities = {}
    for row in rows:
        if row["runtime"] and row["kind"] in ("component", "internal-component/public-subpath", "directive"):
            identities.setdefault((row["source_path"], row["source_local"]), []).append(row)
    canonical = {}
    for identity, values in identities.items():
        # Prefer installed El names, then descriptive N names over abbreviations.
        preferred = sorted(values, key=lambda row: (not row["export"].startswith("El"), -len(row["export"]), row["export"]))[0]
        canonical[identity] = preferred
    for row in rows:
        if not row["runtime"]:
            continue
        preferred = canonical.get((row["source_path"], row["source_local"]))
        if preferred and row["export"] != preferred["export"]:
            row["alias_of"] = preferred["export"]
            row["kind"] = {"component": "component-alias", "internal-component/public-subpath": "internal-component-alias/public-subpath", "directive": "directive-alias"}[preferred["kind"]]
        else:
            row["alias_of"] = None
    runtime = {(row["entry"], row["export"]): row for row in rows if row["runtime"]}
    for row in rows:
        if not row["runtime"]:
            counterpart = runtime.get((row["entry"].replace(".d.ts", ".mjs"), row["export"]))
            row["runtime_kind"] = counterpart["kind"] if counterpart else None
            row["alias_of"] = counterpart["alias_of"] if counterpart else None
    assert all(row.get("alias_of") != row["export"] for row in rows)


def apex_apis(mapping):
    result = {}
    for key, relative in mapping["files"].items():
        content = (ROOT / relative).read_bytes()
        result[key] = (relative, content.decode("utf-8"), sha256(content).hexdigest())
    @lru_cache(maxsize=None)
    def cached_expand(tokens):
        found = []
        for token in tokens:
            key, symbol = token.split(":", 1)
            relative, text, digest = result[key]
            leaf = symbol.split("::")[-1]
            match = re.search(r"\bpub\s+(?:(?:const|async)\s+)?(?:struct|enum|type|fn)\s+" + re.escape(leaf) + r"\b", text)
            assert match, f"missing public Apex declaration {relative}:{symbol}"
            crate_path = str(PurePosixPath(relative).parents[len(PurePosixPath(relative).parts) - 3])
            assert crate_path.startswith("crates/"), relative
            crate_name = PurePosixPath(crate_path).name.replace("-", "_")
            module = PurePosixPath(relative).stem
            owner = symbol.split("::")[0]
            if "/widgets/" in relative:
                export_source = "crates/apex-components/src/widgets/mod.rs"
                export_text = (ROOT / export_source).read_text(encoding="utf-8")
                exported_module = re.search(r"\bpub mod " + re.escape(module) + r"\s*;", export_text)
                public_path = crate_name + "::widgets::" + (module + "::" if exported_module else "") + symbol
            elif "/css/" in relative:
                export_source = "crates/apex-components/src/css/mod.rs"
                export_text = (ROOT / export_source).read_text(encoding="utf-8")
                exported_module = None
                public_path = crate_name + "::css::" + symbol
            else:
                export_source = crate_path + "/src/lib.rs"
                export_text = (ROOT / export_source).read_text(encoding="utf-8")
                exported_module = None
                public_path = crate_name + "::" + symbol
            exported = exported_module
            if not exported:
                source_module = IDENT if "::" in symbol else re.escape(module)
                if "::" in symbol:
                    assert re.search(r"\bimpl\b[^\n{]*\b" + re.escape(owner) + r"\b", text), symbol
                exported = next((value for value in re.finditer(r"\bpub use " + source_module + r"::(?:\{([^}]+)\}|(" + IDENT + r"))\s*;", export_text) if re.search(r"\b" + re.escape(owner) + r"\b", value[1] or value[2])), None)
            assert exported, f"Apex declaration is not publicly reachable: {relative}:{symbol}"
            found.append({"symbol": symbol, "path": relative, "line": text.count("\n", 0, match.start()) + 1, "sha256": digest, "public_path": public_path, "export_source": export_source, "export_line": export_text.count("\n", 0, exported.start()) + 1, "export_sha256": sha256((ROOT / export_source).read_bytes()).hexdigest()})
        return found
    return lambda tokens: cached_expand(tuple(tokens))


def contracts(package, paths):
    candidates = set(paths)
    for path in paths:
        for target, _ in package.parsed(path)[0].values():
            resolved = package.resolve(path, target)
            if resolved and (family(resolved, package.name) == family(path, package.name) or "/hooks/" in resolved or "/_mixins/" in resolved):
                candidates.add(resolved)
    output = {}
    for contract, pattern in CONTRACTS.items():
        sources = []
        for path in sorted(candidates):
            text = package.read(path).decode("utf-8")
            lines = sorted({text.count("\n", 0, match.start()) + 1 for match in re.finditer(pattern, text)})
            if lines:
                sources.append({"path": path, "sha256": sha256(package.read(path)).hexdigest(), "anchor_lines": lines[:8], "anchors_truncated": len(lines) > 8})
        output[contract] = {"status": "待逐项提取与差分", "sources": sources, "fallback_declarations": sorted(paths) if not sources else []}
    return output, candidates


def build():
    mapping_bytes = (EVIDENCE / "apex-map.json").read_bytes()
    mapping = json.loads(mapping_bytes)
    expand = apex_apis(mapping)
    metadata = {item["package"]: item for item in json.loads((FROZEN / "npm-inspection.json").read_bytes())}
    artifacts = {item["package"]: item for item in json.loads((FROZEN / "npm-artifacts.json").read_bytes())}
    catalog = {"as_of": "2026-12-11", "scope": "frozen public ESM and declaration root/family entries; no runtime parity or performance claims", "apex_map_sha256": sha256(mapping_bytes).hexdigest(), "packages": [], "components": [], "public_exports": [], "source_files": []}
    for name in VERSIONS:
        package = Package(artifacts[name], metadata[name])
        rows, source_paths = [], {"package/package.json"}
        for entry in package.entries():
            runtime = entry.endswith(".mjs")
            for symbol, (local, target, type_only) in sorted(package.parsed(entry)[1].items()):
                origin, original = package.origin(entry, symbol)
                direct = package.resolve(entry, target) if target and not target.startswith("package/") else target
                if not direct and local in package.parsed(entry)[0]:
                    direct = package.resolve(entry, package.parsed(entry)[0][local][0])
                source_paths.update([entry, origin])
                if direct:
                    source_paths.add(direct)
                row = {"package": name, "entry": entry, "entry_sha256": sha256(package.read(entry)).hexdigest(), "export": symbol, "runtime": runtime, "explicit_type_only": type_only, "kind": kind(symbol, origin, runtime, name), "source_path": origin, "source_sha256": sha256(package.read(origin)).hexdigest(), "source_local": original, "declaration_path": direct or entry, "declaration_sha256": sha256(package.read(direct or entry)).hexdigest()}
                rows.append(row)
        classify_aliases(rows)
        for row in rows:
            row["apex"] = expand(mapping["symbols"].get(row["export"], mapping["families"].get(family(row["source_path"], name), []))) if row["kind"] in NATIVE_KINDS else []
            row["status"] = "待验收（仅有局部原生 API）" if row["apex"] else "待实现" if row["kind"] in NATIVE_KINDS else "非组件：辅助或声明契约另行核对"
        # Every canonical public component name receives all root/family provenance.
        names = sorted({row["export"] for row in rows if row["kind"] in ("component", "component-alias", "internal-component/public-subpath", "internal-component-alias/public-subpath") and row["export"] != "default"})
        for symbol in names:
            component_rows = [row for row in rows if row["export"] == symbol]
            runtime_rows = [row for row in component_rows if row["runtime"]]
            assert runtime_rows, symbol
            root_rows = [row for row in runtime_rows if row["entry"] == "package/es/index.mjs"]
            primary = (root_rows or runtime_rows)[0]
            paths = {row["source_path"] for row in component_rows} | {row["declaration_path"] for row in component_rows}
            contract_info, extra_paths = contracts(package, paths)
            source_paths.update(extra_paths)
            family_name = family(primary["source_path"], name)
            catalog["components"].append({"package": name, "version": package.version, "name": symbol, "kind": primary["kind"], "alias_of": primary["alias_of"], "family": family_name, "root_exported": bool(root_rows), "entries": sorted({row["entry"] for row in component_rows}), "source_path": primary["source_path"], "source_sha256": primary["source_sha256"], "apex": primary["apex"], "status": primary["status"], "implementation_gap": mapping["implementation_gaps"].get(family_name), "contracts": contract_info})
        for path in sorted(source_paths):
            blob = package.read(path)
            catalog["source_files"].append({"package": name, "path": path, "bytes": len(blob), "sha256": sha256(blob).hexdigest()})
        package.verification["audited_entries"] = package.entries()
        package.verification["entry_export_kinds"] = dict(sorted(Counter(row["kind"] for row in rows).items()))
        catalog["packages"].append(package.verification)
        catalog["public_exports"].extend(rows)
        assert all(path in package.members for path in source_paths)
        assert len(rows) == sum(len(package.parsed(entry)[1]) for entry in package.entries())
        assert all(symbol in {row["export"] for row in rows if row["kind"] in NATIVE_KINDS} for symbol in names)
    # All mapping tokens, including not currently used families, must reference real APIs.
    for tokens in (*mapping["families"].values(), *mapping["symbols"].values()):
        expand(tokens)
    return catalog


def render(catalog):
    outputs = {"catalog.json": json.dumps(catalog, ensure_ascii=False, indent=2) + "\n"}
    export_lines = ["package\tentry\texport\tkind\talias_of\tsource_path\tsource_sha256\tstatus\tapex"]
    for row in catalog["public_exports"]:
        api = ";".join(f"{item['path']}:{item['line']}::{item['symbol']}" for item in row["apex"])
        export_lines.append("\t".join(str(row[key] or "") for key in ("package", "entry", "export", "kind", "alias_of", "source_path", "source_sha256", "status")) + "\t" + api)
    outputs["public-exports.tsv"] = "\n".join(export_lines) + "\n"
    outputs["source-files.tsv"] = "package\tpath\tbytes\tsha256\n" + "".join(f"{row['package']}\t{row['path']}\t{row['bytes']}\t{row['sha256']}\n" for row in catalog["source_files"])
    lines = ["# 官方组件入口与 Apex 映射", "", "所有条目均待实现或待验收；下表不是功能通过率。保留同源别名和公开子路径内部组件，分类不作为功能分母。五类契约的来源路径、哈希和有界定位线索见 `catalog.json`。", "", "| 包 | 组件/子组件 | 分类/别名 | family | 原生 API（局部复用） | 状态 | 已确认实现缺口 |", "| --- | --- | --- | --- | --- | --- | --- |"]
    for row in catalog["components"]:
        api = "<br>".join(f"`{item['symbol']}` · `{item['path']}:{item['line']}`" for item in row["apex"]) or "未找到对应 API"
        classification = row["kind"] + (" → `" + row["alias_of"] + "`" if row["alias_of"] else "")
        lines.append(f"| {row['package']} | `{row['name']}` | {classification} | `{row['family']}` | {api} | {row['status']} | {row['implementation_gap'] or '需按上游 props/events/slots/model/a11y 来源逐项核验'} |")
    outputs["components.md"] = "\n".join(lines) + "\n"
    lines = ["# 官方指令、组合函数与服务入口", "", "同名同源的根/子路径入口合并显示；原始每入口记录和哈希见 `public-exports.tsv` / `catalog.json`。所有对应能力均待实现或待契约验收。", "", "| 包 | 导出 | 分类/别名 | 来源 | Apex 局部 API | 状态 |", "| --- | --- | --- | --- | --- | --- |"]
    capabilities = {}
    for row in catalog["public_exports"]:
        if row["runtime"] and row["kind"] in ("directive", "directive-alias", "composable", "service/plugin") and row["export"] != "default":
            capabilities.setdefault((row["package"], row["export"], row["source_path"], row["source_local"]), row)
    for _, row in sorted(capabilities.items()):
        api = "<br>".join(f"`{item['public_path']}` · `{item['path']}:{item['line']}`" for item in row["apex"]) or "未找到对应 API"
        classification = row["kind"] + (" → `" + row["alias_of"] + "`" if row["alias_of"] else "")
        lines.append(f"| {row['package']} | `{row['export']}` | {classification} | `{row['source_path']}` | {api} | {row['status']} |")
    outputs["capabilities.md"] = "\n".join(lines) + "\n"
    return outputs


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--write", action="store_true", help="write only this audit's generated evidence")
    args = parser.parse_args()
    if not __debug__:
        parser.error("byte/source validation assertions require Python without -O")
    self_test()
    catalog = build()
    for name, content in render(catalog).items():
        path = EVIDENCE / name
        encoded = content.encode("utf-8")
        if args.write:
            path.write_bytes(encoded)
        else:
            assert path.read_bytes() == encoded, f"stale generated evidence: {path.relative_to(ROOT)}"
    print("Verified complete archive bytes, package identities, public entry exports, source hashes, and Apex declarations; no parity/performance pass inferred.")


if __name__ == "__main__":
    main()
