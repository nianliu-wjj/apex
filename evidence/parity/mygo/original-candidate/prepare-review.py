"""Prepare MyGo-specific source navigation with project-derived snapshot counts."""
import ast
from hashlib import sha256
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
OUT = Path(__file__).resolve().parent
sites = [
    ("M01", "mygo", "docs/ui/text-input-client.md", "## Client contract", 2, 28),
    ("M01", "mygo", "ui/text_input_client.go", "type TextInputClient interface {", 18, 13),
    ("M01", "mygo", "ui/text_input_client.go", "func (a *textInputAdapter) client()", 4, 28),
    ("M01", "apex", "crates/apex-platform/src/chrome.rs", "pub struct SurroundingTextReply {", 7, 48),
    ("M01", "apex", "crates/apex-platform/src/chrome.rs", "pub struct ImeReplaceRequest {", 3, 28),
    ("M01", "apex", "crates/apex-platform/src/window.rs", "pub fn set_ime_cursor_area", 15, 13),
    ("M01", "apex", "crates/apex-runtime/src/input.rs", "Event::Ime(ime) if ui.accepts_text()", 3, 52),
    ("M02", "mygo", "docs/ui/web-view.md", "## What shows over it", 3, 31),
    ("M02", "mygo", "docs/ui/web-view.md", "## Keys the page leaves", 4, 45),
    ("M02", "apex", "crates/apex-runtime/src/native_view.rs", "pub trait NativeChild {", 3, 17),
    ("M02", "apex", "crates/apex-runtime/src/native_view.rs", "fn visible_placement", 3, 17),
    ("M02", "apex", "crates/apex-runtime/src/native_view.rs", "pub fn new(window: &Window, html:", 9, 20),
    ("M03", "mygo", "docs/bindings.md", "## The generated client", 3, 38),
    ("M03", "mygo", "docs/bindings.md", "## Who may call", 2, 22),
    ("M03", "mygo", "ipc.go", "func Bind(services ...any)", 9, 25),
    ("M03", "mygo", "ipc.go", "func handleCall(w *Window", 3, 46),
    ("M03", "mygo", "typescript.go", "func GenerateTypeScript()", 8, 40),
    ("M03", "apex", "crates/apex-app/src/ipc.rs", "pub fn write_frame(", 7, 30),
    ("M03", "apex", "crates/apex-app/src/plugin.rs", "pub enum PluginCapability {", 2, 31),
    ("M04", "mygo", "docs/ui/shaders.md", "## The language", 2, 42),
    ("M04", "mygo", "ui/shader/shader.go", "func Compile(src string)", 4, 44),
    ("M04", "mygo", "internal/shaderir/interp/interp.go", "func New(p *shaderir.Program)", 4, 33),
    ("M04", "apex", "crates/apex-render/src/effects_v6.rs", "pub fn evaluate_cpu_twin", 3, 36),
    ("M04", "apex", "crates/apex-render/src/shadertoy.rs", "pub struct ShaderToyGraph {", 4, 24),
    ("M05", "mygo", "audio/audio.go", "func DecodeSound(data []byte)", 3, 23),
    ("M05", "mygo", "audio/audio.go", "func OpenStream(r io.ReadSeeker)", 4, 17),
    ("M05", "mygo", "audio/output.go", "func run()", 3, 43),
    ("M05", "mygo", "ui/video/video.go", "func OpenData(data []byte)", 4, 18),
    ("M05", "mygo", "ui/video/matrix_test.go", "{file: \"ts_h264_aac.ts\"", 5, 21),
    ("M05", "apex", "crates/apex-assets/src/media_pdf.rs", "pub struct MediaViewModel {", 5, 51),
    ("M06", "mygo", "docs/distribution.md", "### Signing and notarization", 2, 31),
    ("M06", "mygo", "docs/distribution.md", "## Linux", 2, 64),
    ("M06", "mygo", "cmd/mygo/build.go", "func writeLinuxPackages(", 3, 39),
    ("M06", "apex", "crates/apex-cli/src/packager.rs", "pub enum TargetPlatform {", 3, 30),
    ("M06", "apex", "crates/apex-cli/src/packager.rs", "pub fn package_app(config:", 4, 70),
    ("M06", "apex", "crates/apex-cli/src/updater.rs", "pub fn apply_verified_update(", 9, 26),
    ("M07", "mygo", "docs/mobile/building.md", "## Building", 0, 29),
    ("M07", "mygo", "docs/ui/browsers.md", "## What works", 2, 36),
    ("M07", "apex", "crates/apex-app/src/host_driver.rs", "pub struct HostDriver {", 4, 37),
    ("M07", "apex", "crates/apex-app/src/host_driver.rs", "pub fn pixels(&self)", 5, 9),
    ("M08", "mygo", "docs/ui/accessibility.md", "## Announcements", 2, 25),
    ("M08", "apex", "crates/apex-runtime/src/accessibility.rs", "(Action::SetTextSelection, Some(", 3, 49),
    ("M08", "apex", "crates/apex-runtime/src/accessibility.rs", "node.set_live(if role", 3, 13),
    ("M08", "apex", "crates/apex-runtime/src/a11y_peer.rs", "pub struct LiveRegionQueue {", 3, 57),
    ("M08", "apex", "docs/ui-docs/REA-ATLAS.md", "# 14. mygo", 0, 100),
]
template = ROOT / "target/reference/viva-inventory-proposed/audit-viva-review.py"
source = template.read_text(encoding="utf-8").replace("VIVA", "MYGO").replace("Viva", "MyGo").replace("viva", "mygo")
source = source.replace("92ab4d138411f2c306450e58c820b96bfad12473", "a6b1443931c10e6308c5fec726ec9544ee54bba5")
source = source.replace("b002d51ff324961eaad5be1142c05639a550d727a1ef5a1fa1707fbc73ba82d7", sha256((OUT / "source-manifest.sha256").read_bytes()).hexdigest())
start, end = source.index("SITES = ["), source.index("\n\n\ndef canonical")
source = source[:start] + "SITES = " + repr(sites) + source[end:]
ast.parse(source)
assert "VIVA" not in source and "viva" not in source and "0.6.12" not in source
destination = OUT / "audit-mygo-review.py"
assert not destination.exists()
destination.write_bytes(source.encode())
print({"review_site_count": len(sites), "selected_files": len({(row[1], row[2]) for row in sites}),
    "apex_snapshot_files": len({row[2] for row in sites if row[1] == "apex"})})
