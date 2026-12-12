"""Capture one immutable Jalium/Apex source review; no runtime or upstream execution."""
from datetime import datetime, timezone
from hashlib import sha256
import json
from pathlib import Path
import subprocess

ROOT = next(parent for parent in Path(__file__).resolve().parents if (parent / "Cargo.toml").is_file() and (parent / "crates").is_dir())
OUT = Path(__file__).resolve().parent / "candidate/evidence/parity/jalium/current-review"
CACHE = ROOT / "target/reference/jalium-inventory-proposed"
COMMIT = "73d582762a99e6eec320739b0c79d530aeab16ff"
SOURCE = CACHE / "repository-source" / ("Jalium.UI-" + COMMIT)
assert not (OUT / "source-review.json").exists(), "never recapture a historical review"


def canonical(raw):
    return raw.replace(b"\r\n", b"\n")


def put(path, raw):
    destination = (OUT / path).resolve()
    assert destination.is_relative_to(OUT) and not destination.exists() and not destination.is_symlink(), path
    destination.parent.mkdir(parents=True, exist_ok=True)
    destination.write_bytes(raw)


def git(*arguments):
    command = ["git", *arguments]
    result = subprocess.run(command, cwd=ROOT, capture_output=True, check=True, timeout=30)
    return result.stdout


head = git("rev-parse", "HEAD").decode().strip()
status_before = git("status", "--porcelain=v1", "-uno")
put("apex-git-head-at-review.raw", (head + "\n").encode())
put("apex-git-status-before-review.raw", status_before)
manifest_raw = (OUT / "repository-manifest.sha256").read_bytes()
manifest = {line.split("  ", 1)[1]: line.split("  ", 1)[0] for line in manifest_raw.decode().splitlines()}

groups = [
    {"id": "J01", "feature": "dependency properties / binding / template precedence",
     "already_in_apex": "Typed Property/PropertySlot inheritance, six-tier ValueStore, one/two-way/derived Binding, ResourceDictionary, ControlTemplate and ContentPresenter are implemented.",
     "remaining": "Equivalent owner/type/read-only/attached metadata registration, coercion/validation callbacks, template/trigger/CssState/CssBase/VisualState precedence and live source introspection are not established by the current authoring model. MultiBinding/PriorityBinding integration remains unverified.",
     "sites": [
         ("jalium", "src/managed/Jalium.UI.Core/DependencyProperty.cs", "public static DependencyPropertyKey RegisterAttachedReadOnly("),
         ("jalium", "src/managed/Jalium.UI.Core/DependencyObject.cs", "public void CoerceValue(DependencyProperty dp)"),
         ("jalium", "src/managed/Jalium.UI.Core/DependencyValueStore.cs", "internal enum Layer : byte"),
         ("jalium", "src/managed/Jalium.UI.Core/Data/BindingOperations.cs", "public static BindingExpressionBase SetBinding("),
         ("apex", "crates/apex-components/src/authoring.rs", "pub struct Property<T: Clone>"),
         ("apex", "crates/apex-components/src/authoring.rs", "pub fn effective(&self) -> T"),
         ("apex", "crates/apex-reactive/src/cascade.rs", "pub enum ValuePriority"),
     ]},
    {"id": "J02", "feature": "JALXAML / code generation / live hot reload",
     "already_in_apex": "Element authoring/templates, HotPatchSession atomic map updates with rollback/preserved state and HotSwapCoordinator ABI/module handoff exist.",
     "remaining": "JALXAML resource/pack URI/Razor/code-behind/source-generator equivalent and applying a structural patch to live Element trees/binding/template ownership are not established. A style/label map and module swap do not prove that runtime contract.",
     "sites": [
         ("jalium", "src/managed/Jalium.UI.Xaml/JalxamlLoader.cs", "public static object Parse(string jalxaml)"),
         ("jalium", "src/managed/Jalium.UI.Xaml/HotReloadRuntime.cs", "public static HotReloadPatchResult ApplyPatch(string xClass, string filePath, string content)"),
         ("jalium", "src/managed/Jalium.UI.Xaml/HotReloadRuntime.cs", "private static void ApplyElementPatch(FrameworkElement target, FrameworkElement source, PatchCounters counters)"),
         ("apex", "crates/apex-inspector/src/tooling_v6.rs", "pub fn apply_batch(&mut self, patches: &[ViewPatch])"),
         ("apex", "crates/apex-runtime/src/hotswap.rs", "pub struct HotSwapCoordinator"),
     ]},
    {"id": "J03", "feature": "CSS selectors / cascade / layout integration",
     "already_in_apex": "Eight CSS modules implement selector matching, specificity, media, inheritance/custom variables, important declarations, keyframes, Less transformation, layer ordering and container-width helper models.",
     "remaining": "Main Selector AST has seven pseudo-classes and lacks relational/functional/advanced structural selectors and general sibling matching. Main compute_style sorts only important/specificity/source order; full layer/revert/container/advanced authoring semantics wired into the live layout remain unverified. Upstream CSS authoring inventory explicitly is not rendering conformance.",
     "sites": [
         ("jalium", "src/managed/Jalium.UI.Core/Css/CssSelector.cs", "internal enum CssCombinator : byte"),
         ("jalium", "src/managed/Jalium.UI.Core/Css/CssSelector.cs", "internal enum CssPseudoClass : byte"),
         ("jalium", "src/managed/Jalium.UI.Core/Css/CssStyleSheet.cs", "public static CssStyleSheet Parse(string cssText, string? sourceLabel = null)"),
         ("apex", "crates/apex-components/src/css/selector.rs", "pub enum PseudoClass"),
         ("apex", "crates/apex-components/src/css/stylesheet.rs", "pub fn compute_style("),
         ("apex", "crates/apex-components/src/css/less.rs", "pub struct CssLayerOrder"),
         ("apex", "crates/apex-components/src/css/runtime.rs", "pub struct StyleEngine"),
     ]},
    {"id": "J04", "feature": "vertical writing / ruby / text shaping",
     "already_in_apex": "TextSystem shaping, per-run foregrounds, bidi/RTL caret and selection, line-height, viewport shaping/cache, font aliases and atlas exist; vertical ordering of horizontal lines is not a vertical writing mode.",
     "remaining": "CSS writing-mode/text-orientation with ruby annotation box/merge/inter-character/line-break/painting semantics is not established across shaping, layout, caret/hit testing and renderer. Requires actual behavioral/pixel fixtures, not keyword counts.",
     "sites": [
         ("jalium", "src/managed/Jalium.UI.Core/Css/CssRubyWritingMode.cs", "internal static object? Coerce(DependencyObject target, object? authored)"),
         ("jalium", "src/managed/Jalium.UI.Controls/TextBlock.CssInline.Ruby.cs", "private static bool RubyAutoOpportunity("),
         ("apex", "crates/apex-text/src/shape.rs", "pub struct TextStyle<'a>"),
         ("apex", "crates/apex-text/src/shape.rs", "pub fn shape_with_foregrounds("),
         ("apex", "crates/apex-components/src/css/stylesheet.rs", "el = el.direction(Direction::Rtl);"),
     ]},
    {"id": "J05", "feature": "DataGrid editing / details / selection / virtualization",
     "already_in_apex": "DataGridModel stable-key selection, details state, frozen counts, column reorder and range selection plus CellDelegate editing protocol exist. virtual_table_windowed implements row/column windowing and pinned leading columns. DataGridView already renders roles and selection highlights.",
     "remaining": "DataGridView.view enumerates all model rows and formats two text cells; frozen header uses a pin label. It does not connect CellDelegate editors/commit/cancel/validation transactions, details presentation and full selection/clipboard/column commands to a windowed interactive grid. Do not report the existing models or virtual table primitive missing.",
     "sites": [
         ("jalium", "src/managed/Jalium.UI.Controls/DataGrid.cs", "public bool BeginEdit() => BeginEdit(null!);"),
         ("jalium", "src/managed/Jalium.UI.Controls/DataGrid.cs", "public bool CommitEdit(DataGridEditingUnit editingUnit, bool exitEditingMode)"),
         ("apex", "crates/apex-components/src/datagrid.rs", "pub trait CellDelegate<R>"),
         ("apex", "crates/apex-components/src/datagrid.rs", "pub struct DataGridModel<K, R>"),
         ("apex", "crates/apex-components/src/table.rs", "pub fn virtual_table_windowed("),
         ("apex", "crates/apex-components/src/widgets/views_v2.rs", "for row in self.model.rows()"),
     ]},
    {"id": "J06", "feature": "editor / language server client",
     "already_in_apex": "CompletionList, indentation/search/bracket/symbol/rich-text helpers, SyntaxRegistry/Vim/BidiSticky and revision-gated LspPipeline requests/cancel/stale-response rejection/diagnostics exist.",
     "remaining": "Live JSON-RPC process transport/restart/shutdown and typed WorkspaceEdit/CodeLens/InlayHint/FoldingRange client requests integrated with the editor remain unverified. The in-memory response table is useful existing work; it is not a complete language server process client.",
     "sites": [
         ("jalium", "src/managed/Jalium.UI.Controls/Editor/LanguageServer/Client/LanguageServerProcess.cs", "internal sealed class LanguageServerProcess : IAsyncDisposable"),
         ("jalium", "src/managed/Jalium.UI.Controls/Editor/LanguageServer/Client/LspClient.cs", "public Task<CodeLens[]?> RequestCodeLensAsync("),
         ("apex", "crates/apex-editor/src/syntax_lsp_vim.rs", "pub struct LspPipeline"),
         ("apex", "crates/apex-editor/src/syntax_lsp_vim.rs", "pub fn complete_response("),
         ("apex", "crates/apex-editor/src/pro_v3.rs", "pub struct CompletionList"),
     ]},
    {"id": "J07", "feature": "live developer property / binding inspection",
     "already_in_apex": "Inspector reports, nine DevTools tabs/workspace, record_property_source, property grid model, profiler/tools/repl and hot-patch map models exist.",
     "remaining": "DevToolsDependencyPropertyModel equivalent live property/source/binding subscription, typed editor write-back/read-only/validation and disposal integration is not established. Manually recording source strings is not automatic dependency-source observation.",
     "sites": [
         ("jalium", "src/managed/Jalium.UI.Controls/DevTools/DevToolsDependencyPropertyModel.cs", "private void Refresh(bool notifyValue = true)"),
         ("jalium", "src/managed/Jalium.UI.Controls/DevTools/DevToolsDependencyPropertyModel.cs", "public void Dispose()"),
         ("apex", "crates/apex-inspector/src/devtools.rs", "pub fn record_property_source("),
         ("apex", "crates/apex-components/src/widgets/views_v2.rs", "pub struct PropertyGridModel"),
     ]},
    {"id": "J08", "feature": "native rendering / frame pacing / platform and input",
     "already_in_apex": "Native windows, GPU/software paths, FrameRequester weak ownership/worker wake, retained ViewHost and Scene synchronization are implemented; root separately owns Windows functional/performance evidence.",
     "remaining": "Whole managed/native/backend/shader/input/platform/packaging contracts still require a semantic acceptance matrix and actual Windows validation; source identity does not pass them. Latest strict 120/144/165/180Hz, scanout, pixel and macOS/Linux behavior cannot be inferred from these files or upstream capability docs.",
     "sites": [
         ("jalium", "src/managed/Jalium.UI.Core/CompositionTarget.cs", "internal static void RequestFrame()"),
         ("jalium", "src/managed/Jalium.UI.Interop/RenderBackendSelector.cs", "internal static RenderBackend ResolvePreferredBackend("),
         ("jalium", "src/managed/Jalium.UI.Input/Gestures/GestureRecognizer.cs", "internal sealed class GestureRecognizer"),
         ("apex", "crates/apex-runtime/src/desktop.rs", "pub struct FrameRequester("),
         ("apex", "crates/apex-runtime/src/view.rs", "pub struct ViewHost"),
     ]},
]
source_files, sites, captured = [], [], {}
for group in groups:
    group["acceptance_status"] = "not_verified"
    group["is_full_feature_denominator"] = False
    locators = group.pop("sites")
    group["site_indices"] = []
    for project, path, anchor in locators:
        base = SOURCE if project == "jalium" else ROOT
        key = project, path
        if key not in captured:
            raw = (base / path).read_bytes()
            if project == "jalium":
                assert path in manifest and sha256(raw).hexdigest() == manifest[path], path
            captured[key] = raw
            record = {"project": project, "path": path, "bytes": len(raw), "sha256": sha256(raw).hexdigest(),
                "canonical_lf_sha256": sha256(canonical(raw)).hexdigest()}
            source_files.append(record)
            put(("official-review-source/" if project == "jalium" else "apex-source-snapshot/") + path, raw)
        raw = captured[key]
        lines = canonical(raw).decode("utf-8-sig").splitlines(keepends=True)
        matches = [n for n, line in enumerate(lines, 1) if anchor in line]
        # One explicit overload signature may legitimately occur twice; the selected
        # occurrence is recorded together with all matching lines for transparent review.
        assert matches, (project, path, anchor)
        line = matches[0]
        start, end = max(1, line - 5), min(len(lines), line + 42)
        excerpt = "".join(lines[start - 1:end])
        group["site_indices"].append(len(sites))
        sites.append({"group": group["id"], "project": project, "path": path, "anchor": anchor,
            "anchor_matching_lines": matches, "selected_occurrence": 0, "anchor_line": line,
            "start_line": start, "end_line": end, "excerpt": excerpt,
            "excerpt_canonical_lf_sha256": sha256(excerpt.encode()).hexdigest()})
for key, raw in captured.items():
    base = SOURCE if key[0] == "jalium" else ROOT
    assert (base / key[1]).read_bytes() == raw, "source changed during capture: " + str(key)
assert git("rev-parse", "HEAD").decode().strip() == head, "HEAD changed during source capture"
status_after = git("status", "--porcelain=v1", "-uno")
put("apex-git-status-after-review.raw", status_after)
rea = (ROOT / "docs/ui-docs/REA-ATLAS.md").read_bytes()
rea_lines = canonical(rea).decode().splitlines(keepends=True)
start = next(n for n, line in enumerate(rea_lines) if line.rstrip() == "# 04. Jalium.UI")
finish = next(n for n in range(start + 1, len(rea_lines)) if rea_lines[n].startswith("# 05."))
rea_excerpt = "".join(rea_lines[start:finish]).encode()
put("rea-jalium-lead-excerpt.md", rea_excerpt)
put("rea-source-snapshot/docs/ui-docs/REA-ATLAS.md", rea)
record = {"repository": "VeryJokerJal/Jalium.UI", "version": "26.11.2", "jalium_commit": COMMIT,
    "jalium_source_manifest_sha256": sha256(manifest_raw).hexdigest(),
    "apex_git_head": head, "observed_at_utc": datetime.now(timezone.utc).isoformat(),
    "apex_source_is_dirty_snapshot": bool(status_before), "apex_selected_sources_unchanged_during_capture": True,
    "apex_status_before_sha256": sha256(status_before).hexdigest(), "apex_status_after_sha256": sha256(status_after).hexdigest(),
    "apex_unrelated_tracked_status_changed_during_capture": status_before != status_after,
    "source_files": source_files, "sites": sites, "selected_behavior_groups": groups,
    "rea": {"path": "docs/ui-docs/REA-ATLAS.md", "raw_bytes": len(rea), "raw_sha256": sha256(rea).hexdigest(),
        "canonical_lf_sha256": sha256(canonical(rea)).hexdigest(),
        "excerpt_start_line": start + 1, "excerpt_end_line": finish, "excerpt_sha256": sha256(rea_excerpt).hexdigest(),
        "old_version_is_navigation_lead_only": "26.11.1", "old_counts_not_current_repository_denominator": True},
    "source_review_revision": 2, "previous_source_review_sha256": "6f91b99dfd2dba92d1cdb8a1fd932374ab092305bad490f17a6cc6ca1ab80a1a",
    "new_snapshot_does_not_refresh_original_evidence": True, "status": "source_locations_reviewed_behavior_not_executed", "functional_denominator": "not_established",
    "full_parity": "not_verified", "performance": "not_measured", "upstream_executed": False}
put("source-review.json", (json.dumps(record, indent=2, ensure_ascii=False) + "\n").encode())
print(json.dumps({"source_files": len(source_files), "apex_source_files": sum(row["project"] == "apex" for row in source_files),
    "jalium_source_files": sum(row["project"] == "jalium" for row in source_files), "source_sites": len(sites),
    "behavior_groups": len(groups), "apex_git_head": head, "apex_source_is_dirty_snapshot": bool(status_before),
    "source_review_sha256": sha256((OUT / "source-review.json").read_bytes()).hexdigest(),
    "functional_denominator": "not_established", "full_parity": "not_verified"}, indent=2))
