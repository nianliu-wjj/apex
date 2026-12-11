"""Prepare immutable Viva/Apex source-location reviewer; never execute upstream."""
from pathlib import Path

root = Path(__file__).resolve().parents[3]
out = root / "target/reference/viva-inventory-proposed"
assert Path(__file__).resolve() == out / "prepare-review.py"
source = (root / "target/reference/nsh-inventory-proposed/audit-nsh-review.py").read_text()
source = source.replace("NSH", "VIVA").replace("NSH", "Viva").replace("nsh", "viva")
source = source.replace("24aaed6cad66d4456cbaae5145694dd9c1aafae0", "92ab4d138411f2c306450e58c820b96bfad12473")
source = source.replace("2226d4f5541c981e69d2e6793120059ca6a4cfc6fc5084d030b176f0c918cb48", "b002d51ff324961eaad5be1142c05639a550d727a1ef5a1fa1707fbc73ba82d7")
start, end = source.index("SITES = ["), source.index('\n\n\ndef canonical')
sites = '''SITES = [
    ("V01", "viva", "components/dock.go", "func Dock(bounds gfx.Rect", 22, 42),
    ("V01", "viva", "components/dock.go", "func DockDropAt(bounds gfx.Rect", 5, 14),
    ("V01", "viva", "components/dock.go", "func DockPreview(bounds gfx.Rect", 2, 20),
    ("V01", "apex", "crates/apex-components/src/datagrid.rs", "pub struct DockWorkspace {", 2, 43),
    ("V01", "apex", "crates/apex-components/src/widgets/views_v2.rs", "pub struct DockView {", 2, 45),
    ("V02", "viva", "base/table.go", "type TableState struct {", 4, 24),
    ("V02", "viva", "base/table.go", "func (s *TableState) SortBy(column int)", 6, 30),
    ("V02", "viva", "base/table.go", "func (s *TableState) Key(event gfx.KeyEvent)", 11, 32),
    ("V02", "viva", "base/table_check.go", "func (t *TableDecl) ToggleRow", 5, 32),
    ("V02", "viva", "ui/table_paint.go", "func paintTableHeaderRow", 2, 61),
    ("V02", "apex", "crates/apex-components/src/datagrid.rs", "pub struct DataGridModel<K, R> {", 4, 23),
    ("V02", "apex", "crates/apex-components/src/widgets/views_v2.rs", "pub struct DataGridView<K, R> {", 4, 55),
    ("V02", "apex", "crates/apex-components/src/table.rs", "pub struct TableQuery<'a> {", 3, 51),
    ("V02", "apex", "crates/apex-runtime/src/accessibility.rs", "pub fn perform(&self, ui: &mut Ui", 4, 35),
    ("V02", "apex", "crates/apex-runtime/src/a11y_peer.rs", "pub struct SelectionPattern {", 3, 35),
    ("V03", "viva", "internal/devreload/dev.go", "func Run(ctx context.Context, options Options)", 5, 48),
    ("V03", "viva", "internal/devreload/supervisor.go", "func (value *supervisor) swap(candidate *workerProcess)", 2, 50),
    ("V03", "viva", "internal/devreload/supervisor.go", "func compatibleWindow(current, next", 2, 16),
    ("V03", "apex", "crates/apex-runtime/src/hotswap.rs", "pub trait HotSwapModule {", 2, 28),
    ("V03", "apex", "crates/apex-runtime/src/hotswap.rs", "pub fn swap(", 8, 34),
    ("V03", "apex", "crates/apex-cli/src/dev_reload.rs", "pub struct SnapshotSession {", 2, 32),
    ("V03", "apex", "crates/apex-cli/src/cli.rs", "pub enum Command {", 2, 52),
    ("V04", "viva", "internal/platform/web/render_gl_js.go", "func newGLRenderer(runtime *runtime", 2, 42),
    ("V04", "viva", "internal/platform/web/render_warp_js.go", "func (runtime *runtime) drawWarpedLabel", 2, 35),
    ("V04", "viva", "internal/platform/web/accessibility_js.go", "func newAccessibilityMirror", 3, 45),
    ("V04", "apex", "crates/apex-app/src/host_driver.rs", "pub struct HostDriver {", 3, 46),
    ("V04", "apex", "crates/apex-app/src/host_driver.rs", "pub fn pixels(&self)", 4, 5),
    ("V04", "apex", "crates/apex-cli/src/packager.rs", "pub enum TargetPlatform {", 3, 25),
    ("V05", "viva", "app/secret.go", "ErrSecretStoreFull =", 7, 4),
    ("V05", "viva", "app/secret.go", "func StoreSecret(service, account string", 8, 15),
    ("V05", "viva", "app/user_data.go", "func ProtectUserData(data []byte)", 11, 23),
    ("V05", "viva", "internal/platform/windows/user_data_windows.go", "func userDataCall(proc *syscall.LazyProc", 10, 39),
    ("V05", "apex", "crates/apex-app/src/plugin.rs", "pub enum PluginCapability {", 3, 25),
    ("V06", "viva", "app/web.go", "type WebViewConfig struct {", 4, 68),
    ("V06", "viva", "app/web.go", "func (host *WebHost) Open(config WebViewConfig)", 9, 54),
    ("V06", "viva", "app/web.go", "func (view *WebView) PostMessage(text string)", 9, 16),
    ("V06", "viva", "gfx/native_view.go", "func (canvas *Canvas) NativeView(id NativeViewID", 10, 19),
    ("V06", "apex", "crates/apex-runtime/src/native_view.rs", "pub struct NativeView {", 4, 65),
    ("V06", "apex", "crates/apex-runtime/src/native_view.rs", "pub fn new(window: &Window, html:", 10, 20),
    ("V07", "viva", "internal/render/store.go", "func (store *Store) Apply(changes []scene.Change)", 8, 35),
    ("V07", "apex", "crates/apex-render/src/paths.rs", "pub struct PathGeometryCache {", 4, 52),
    ("V07", "apex", "crates/apex-render/src/paths.rs", "let cached = self.geometry_cache.get_or_tessellate", 7, 22),
    ("V07", "apex", "docs/ui-docs/REA-ATLAS.md", "# 15. viva", 0, 26),
]'''
source = source[:start] + sites + source[end:]
destination = out / "audit-viva-review.py"
assert not destination.exists()
destination.write_bytes(source.encode())
