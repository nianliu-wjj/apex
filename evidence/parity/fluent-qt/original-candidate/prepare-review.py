"""Prepare Fluent-Qt semantic source locations; never execute upstream code."""
import ast
from hashlib import sha256
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
OUT = Path(__file__).resolve().parent
UPSTREAM = OUT / "repository-source/Fluent-Qt-33ab5725a2dfbf78f75971d55b6495f8491afd5c"
sites = [
    ("F01", "fluent-qt", "docs/architecture/qml-bridge.md", "## Application setup", 0, 76),
    ("F01", "fluent-qt", "src/components/qmlbridge/QmlSession.h", "class QmlSession", 4, 57),
    ("F01", "fluent-qt", "src/components/qmlbridge/QmlView.h", "bool setContextObject(", 6, 53),
    ("F01", "apex", "crates/apex-runtime/src/native_view.rs", "pub trait NativeChild {", 4, 32),
    ("F01", "apex", "crates/apex-runtime/src/view.rs", "pub struct ViewHost {", 5, 61),
    ("F02", "fluent-qt", "docs/architecture/window-chrome.md", "## Native maximize-button integration", 0, 35),
    ("F02", "fluent-qt", "src/compatibility/platform/WindowChromeCompat_win.cpp", "int toNativeHitTest(", 5, 62),
    ("F02", "fluent-qt", "src/compatibility/platform/WindowChromeCompat_win.cpp", "// Forward HTMAXBUTTON input to the Qt maximize button", 0, 145),
    ("F02", "apex", "crates/apex-platform/src/chrome.rs", "pub struct TitleBarHitRegion {", 5, 86),
    ("F02", "apex", "crates/apex-platform/src/window.rs", "pub(crate) fn attributes(&self)", 3, 29),
    ("F02", "apex", "crates/apex-platform/src/desktop.rs", "fn window_event(", 3, 32),
    ("F03", "fluent-qt", "docs/architecture/window-chrome.md", "## Typed backdrop state", 0, 70),
    ("F03", "fluent-qt", "src/components/windowing/Window.cpp", "BackdropState Window::paintedFallbackState(", 2, 24),
    ("F03", "fluent-qt", "src/components/windowing/Window.cpp", "void Window::resolveBackdropState(", 2, 46),
    ("F03", "fluent-qt", "src/compatibility/WindowBackdropTypes.h", "struct BackdropState {", 7, 17),
    ("F03", "apex", "crates/apex-platform/src/chrome.rs", "pub fn resolve_surface_contract(", 4, 63),
    ("F03", "apex", "crates/apex-platform/src/chrome.rs", 'reason: String::from("solid opaque requested")', 8, 5),
    ("F03", "apex", "crates/apex-platform/src/window.rs", "pub const fn with_style(", 4, 12),
    ("F04", "fluent-qt", "src/components/foundation/MotionPolicy.h", "class MotionPolicy final", 12, 68),
    ("F04", "fluent-qt", "src/components/foundation/MotionPolicy.cpp", "void MotionPolicy::setMode(", 3, 40),
    ("F04", "apex", "crates/apex-runtime/src/motion.rs", "pub struct MotionPolicy {", 5, 85),
    ("F04", "apex", "crates/apex-runtime/src/motion.rs", "pub fn new(policy: MotionPolicy)", 5, 44),
    ("F04", "apex", "crates/apex-components/src/config.rs", "pub const fn reduced_motion(&self)", 5, 10),
    ("F04", "apex", "crates/apex-components/src/widgets/particle_system.rs", "if !self.preferences.reduced_motion()", 10, 20),
    ("F05", "fluent-qt", "docs/development/accessibility-contract.md", "## Logical navigation items", 0, 30),
    ("F05", "fluent-qt", "src/components/navigation/TabView.h", "struct TabViewItem {", 4, 42),
    ("F05", "fluent-qt", "src/components/navigation/TabView.h", "class TabStrip : public QWidget", 5, 93),
    ("F05", "apex", "crates/apex-components/src/widgets/inputs.rs", "pub struct TabsModel {", 4, 74),
    ("F05", "apex", "crates/apex-components/src/widgets/navigation.rs", "pub fn pivot(", 4, 76),
    ("F05", "apex", "crates/apex-runtime/src/accessibility.rs", "Role::Tab => AccessRole::Tab", 6, 17),
    ("F05", "apex", "crates/apex-runtime/src/accessibility.rs", "node.set_live(if role", 4, 12),
    ("F05", "apex", "crates/apex-runtime/src/a11y_peer.rs", "pub struct LiveRegionQueue {", 4, 51),
    ("F06", "fluent-qt", "bindings/pyside6/README.md", "## Compatibility boundary", 0, 30),
    ("F06", "fluent-qt", "bindings/pyside6/api-manifest.json", '"api_version": "1.13",', 1, 28),
    ("F06", "apex", "crates/apex-app/src/plugin.rs", "pub enum PluginCapability {", 4, 42),
    ("F06", "apex", "crates/apex-cli/src/packager.rs", "pub fn package_app(config:", 4, 54),
    ("F07", "fluent-qt", "docs/development/webassembly-workflow.md", "## Consumer contract", 0, 47),
    ("F07", "fluent-qt", "docs/development/webassembly-workflow.md", "## Browser smoke", 0, 33),
    ("F07", "apex", "crates/apex-app/src/host_driver.rs", "pub struct HostDriver {", 4, 64),
    ("F07", "apex", "crates/apex-app/src/host_driver.rs", "pub fn pixels(&self)", 4, 15),
    ("REA", "apex", "docs/ui-docs/REA-ATLAS.md", "# 01. Fluent-QT", 0, 111),
]
for group, project, relative, anchor, before, after in sites:
    root = UPSTREAM if project == "fluent-qt" else ROOT
    path = (root / relative).resolve()
    assert path.is_relative_to(root) and not path.is_symlink()
    text = path.read_bytes().replace(b"\r\n", b"\n").decode("utf-8")
    matches = [n for n, line in enumerate(text.splitlines(), 1) if anchor in line]
    assert len(matches) == 1, (group, project, relative, anchor, matches)
template = ROOT / "target/reference/mygo-inventory-proposed/audit-mygo-review.py"
assert sha256(template.read_bytes()).hexdigest() == "bfa64763fcac12f23ba86b185d26ac55b37146f4d72db2bfc2d883d777cae7ed"
source = template.read_text(encoding="utf-8")
source = source.replace("MYGO", "UPSTREAM").replace("MyGo", "Fluent-Qt")
source = source.replace("mygo_commit", "fluent_qt_commit").replace("mygo_source_manifest_sha256", "fluent_qt_source_manifest_sha256")
source = source.replace("mygo", "fluent-qt")
source = source.replace("a6b1443931c10e6308c5fec726ec9544ee54bba5", "33ab5725a2dfbf78f75971d55b6495f8491afd5c")
source = source.replace('f"fluent-qt-{COMMIT}"', 'f"Fluent-Qt-{COMMIT}"')
source = source.replace("source-manifest.sha256", "repository-manifest.sha256")
source = source.replace("b2accfbe0601a56b9e7ffcd17fa459dbc92ff0cd302b665aa29108a4fa6094a2", "fc297a893e28f323fbb484348e34880df0ac3114b6c4ad704746bea638469db0")
start, end = source.index("SITES = ["), source.index("\n\n\ndef canonical")
source = source[:start] + "SITES = " + repr(sites) + source[end:]
ast.parse(source)
assert "mygo" not in source and "MYGO" not in source
destination = OUT / "audit-fluent-qt-review.py"
assert not destination.exists(), "do not refresh the prepared immutable review auditor"
destination.write_bytes(source.encode())
print(json.dumps({"review_site_count": len(sites), "selected_files": len({(row[1], row[2]) for row in sites}),
    "apex_snapshot_files": len({row[2] for row in sites if row[1] == "apex"}),
    "auditor_sha256": sha256(source.encode()).hexdigest(), "upstream_executed": False}, indent=2))
