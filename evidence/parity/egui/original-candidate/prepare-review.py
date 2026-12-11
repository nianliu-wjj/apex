"""Prepare only the first egui candidate review; no upstream code is imported."""
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parents[3]
OUT = ROOT / "target/reference/egui-inventory-proposed"
template = (ROOT / "target/reference/viva-inventory-proposed/audit-viva-review.py").read_text(encoding="utf-8")
template = template.replace("VIVA", "EGUI").replace("viva", "egui")
template = template.replace("92ab4d138411f2c306450e58c820b96bfad12473", "41b4e10d14ab9f0ca6cf19c0074a9c1f13813f9e")
template = template.replace("b002d51ff324961eaad5be1142c05639a550d727a1ef5a1fa1707fbc73ba82d7", "0873a18cba96fdc927feeb08c899c5e008bb448bdc0e5315ce72060a7ba2f260")
sites = [
    ("E01", "egui", "crates/egui/src/embedded_view.rs", "pub enum EmbeddedViewPlacement {", 4, 30),
    ("E01", "egui", "crates/egui/src/embedded_view.rs", "pub struct EmbeddedViewOutput {", 5, 48),
    ("E01", "egui", "crates/egui/src/embedded_view.rs", "self.visible.subtract(&self.egui_input_areas)", 12, 5),
    ("E01", "egui", "crates/eframe/src/embedded_view.rs", "pub struct EmbeddedViews {", 12, 32),
    ("E01", "apex", "crates/apex-runtime/src/native_view.rs", "pub struct NativeView {", 5, 40),
    ("E01", "apex", "crates/apex-runtime/src/native_view.rs", "fn visible_placement(ui: &Ui", 3, 17),
    ("E01", "apex", "crates/apex-runtime/src/native_view.rs", "pub fn new(window: &Window, html:", 9, 24),
    ("E02", "egui", "crates/egui-wgpu/src/renderer.rs", "pub trait CallbackTrait: Send + Sync {", 4, 38),
    ("E02", "egui", "crates/egui-wgpu/src/renderer.rs", "user_cmd_bufs.extend(callback.finish_prepare(", 6, 18),
    ("E02", "apex", "crates/apex-scene/src/callback.rs", "pub struct CallbackPrimitive {", 7, 43),
    ("E02", "apex", "crates/apex-software/src/raster.rs", "callback.run_software(pixels.pixels, size, scale, clip_rect);", 8, 6),
    ("E02", "apex", "crates/apex-render/src/quads.rs", "Primitive::Callback(cb) => (cb.bounds(),", 4, 6),
    ("E03", "egui", "crates/egui_kittest/src/lib.rs", "pub struct Harness<'a, State = ()> {", 9, 39),
    ("E03", "egui", "crates/egui_kittest/src/lib.rs", "impl<'tree, 'node, State> Queryable<'tree, 'node, Node<'tree>>", 3, 15),
    ("E03", "egui", "crates/egui_kittest/src/accessibility.rs", "pub fn unnamed_widgets(&self) -> Vec<String> {", 7, 34),
    ("E03", "egui", "crates/egui_kittest/src/node.rs", "pub fn click_accesskit(&self) {", 6, 42),
    ("E03", "apex", "crates/apex-test/src/query.rs", "pub struct SceneQuery<'a> {", 3, 30),
    ("E03", "apex", "crates/apex-test/src/query.rs", "pub fn find_by_role(&self, role: Role)", 4, 19),
    ("E03", "apex", "crates/apex-test/src/harness.rs", "pub struct Harness {", 3, 43),
    ("E03", "apex", "crates/apex-runtime/src/accessibility.rs", "pub fn perform(&self, ui: &mut Ui", 4, 36),
    ("E04", "egui", "crates/eframe/src/web/web_runner.rs", "pub struct WebRunner {", 9, 67),
    ("E04", "egui", "crates/eframe/src/web/embedded_views.rs", "fn route_input(", 6, 45),
    ("E04", "apex", "crates/apex-app/src/host_driver.rs", "pub struct HostDriver {", 9, 50),
    ("E04", "apex", "crates/apex-app/src/host_driver.rs", "pub fn pixels(&self)", 5, 4),
    ("E04", "apex", "crates/apex-cli/src/packager.rs", "pub enum TargetPlatform {", 3, 25),
    ("E05", "egui", "crates/eframe/src/epi.rs", "fn logic(&mut self, ctx: &egui::Context, frame: &mut Frame)", 20, 6),
    ("E05", "egui", "crates/egui/src/context.rs", "pub fn run_logic(&self, new_input: &RawInput", 25, 38),
    ("E05", "apex", "crates/apex-runtime/src/desktop.rs", "if !self.drawable || self.occluded ||", 7, 23),
    ("E06", "egui", "crates/epaint/src/texture_atlas.rs", "pub fn take_delta(&mut self)", 5, 19),
    ("E06", "egui", "crates/egui-wgpu/src/renderer.rs", "pub fn update_texture(", 7, 46),
    ("E06", "apex", "crates/apex-text/src/shape.rs", "pub fn take_atlas_dirty_rects(&mut self)", 5, 14),
    ("E06", "apex", "crates/apex-render/src/surface.rs", "pub fn upload_atlas_dirty_rects(", 3, 18),
    ("E06", "apex", "crates/apex-render/src/textures.rs", "pub(super) fn upload_dirty_rects(", 7, 47),
    ("C01", "egui", "crates/epaint/src/text/fonts.rs", "pub struct ViewportKey(u64);", 8, 27),
    ("C01", "egui", "crates/epaint/src/text/fonts.rs", "pub fn begin_pass(&mut self, options: TextOptions", 5, 22),
    ("C01", "apex", "crates/apex-text/src/shape.rs", "pub fn shape_for_viewport(", 5, 35),
    ("C01", "apex", "crates/apex-runtime/src/view.rs", "TextSystem::new(),", 7, 13),
    ("C02", "egui", "crates/egui/src/context.rs", "let max_passes = self.write(|ctx|", 8, 63),
    ("C02", "egui", "crates/egui/src/context.rs", "pub fn request_discard(&self, reason:", 25, 22),
    ("C02", "apex", "crates/apex-runtime/src/view.rs", "fn sync_budgeted_at(", 3, 94),
    ("REA", "apex", "docs/ui-docs/REA-ATLAS.md", "# 08. egui", 0, 30),
]
replacement = "SITES = " + repr(sites) + "\n"
template, count = re.subn(r"SITES = \[.*?\]\n", lambda _: replacement, template, count=1, flags=re.S)
assert count == 1
for _, project, relative, anchor, _, _ in sites:
    source = OUT / "repository-source/egui-41b4e10d14ab9f0ca6cf19c0074a9c1f13813f9e" if project == "egui" else ROOT
    matches = [n + 1 for n, line in enumerate((source / relative).read_text(encoding="utf-8").splitlines()) if anchor in line]
    assert len(matches) == 1, (project, relative, anchor, matches)
destination = OUT / "audit-egui-review.py"
assert not destination.exists()
destination.write_bytes(template.encode())
print(f"Prepared {len(sites)} unique source sites; no snapshot captured yet")
