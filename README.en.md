# Apex — Native Cross-Platform Rust GPU UI Framework

[简体中文](README.md) | English

**Apex = Retained Scene Graph + Fine-Grained Reactivity + Vue-Style Declarative Authoring + Custom SDF GPU Compositor (`wgpu`) + Deterministic Software Fallback + Native Windows / Linux / macOS Desktop Integration.**

Apex is neither a WebView shell nor a rebuild-every-frame immediate-mode toolkit. It is a production-oriented Rust UI framework designed for demanding desktop applications—multi-document code/Markdown editors, floating telemetry HUDs, terminal workbenches, and enterprise consoles. The workspace consists of **23 modular crates**, enforcing `#![forbid(unsafe_code)]` across all 22 core/application crates (with `unsafe_code = "deny"` restricted exclusively to the isolated platform bridge `apex-macos`), `missing_docs = "deny"`, and zero `unwrap`/`expect`/`panic`.

---

## Key Capabilities

- **On-Demand Scheduling & Zero Idle Frames**: Event-driven desktop and headless loops emit `0` frames, `0` GPU submissions, and `0` background timers while idle.
- **Pixel-Consistent Dual Backends**: `apex-render` (`wgpu` Metal / D3D12 / Vulkan instanced SDF pipeline, range-based incremental uploads, 2-frame in-flight backpressure) and `apex-software` (deterministic CPU rasterizer) consume the exact same `apex-scene::PaintItem` list within `±3/255` channel tolerance at 150% DPI.
- **Fine-Grained Reactivity & Declarative Macros**: Priority-scheduled `Signal` / `Computed` / `Effect` / `Owner` graph paired with compile-time `view!`, `style!`, `#[component]`, `Props`, `Slot`, `Emit`, and keyed reconciliation.
- **Large-Scale Virtualization & 40+ Base+Recipe Widgets**: Fenwick-tree size indexing with stable business-key scroll anchors (`KeyedAnchor`), supporting 100k-row dynamic lists/trees/2D grids and 1024-column tables with pinned leading columns; complete `ConfigProvider` (nested overrides, RTL, density, design tokens), collision-flipping `OverlayRoot`, sync + concurrent async `FormModel` (IME-gated), and 40+ decoupled Base+Recipe controls.
- **Four Specialized Domain Kernels**: Million-line COW `Rope` editor (`apex-editor`), streaming-equivalent Markdown + KaTeX box layout + SVG/HTML/URL sanitization (`apex-markdown`), compact 12-byte `Cell` + circular scrollback terminal emulator (`apex-terminal`), and adaptive Bezier flattening / ear-clipping / chart vector canvas (`apex-canvas`).
- **Transparent / Non-Activating Surfaces & macOS Notch Engine**: Extended `WindowStyle::notch_panel()` contracts in `apex-platform` paired with `apex-macos` single-topology cubic Bezier contours, analytical spring controller, progressive blur halo geometry, and safe `LiquidGlass → Vibrancy → SolidFallback` degradation.
- **Full Engineering & Ecosystem Stack**: Owner-bound `TaskScope` with generation filtering, hot-reload `AppSnapshot` + live theme overrides, `apex-test` (headless `Harness`, `SceneQuery`, masked golden-image diff), `apex-inspector` (frame-drop, layout-overflow, and 16×16 overdraw hotspot locators), `apex-cli` (`init`, 3-platform `package`, SHA-256 `sign`/`verify`, anti-downgrade delta `update`, performance `bench` gate), and `apex-app` (guarded `Navigator`, reactive `Store`, isolated `AppBus`, unified `CommandRegistry`, multi-window `WorkspaceManager`, runtime `I18n`/RTL, atomic `SettingsStore`, transactional ACL `PluginHost`, and Mobile/Web `HostDriver`).
- **Two Project-Agnostic Reusable Foundation Crates**:
  - `apex-log`: **Zero external dependencies**, compile-time level pruning, static callsite caching, hierarchical spans with cross-thread `trace_id`, privacy redaction, bounded `AsyncSink`, and configurable env prefixes (`from_env_with_prefix`) for drop-in reuse in any Rust project.
  - `apex-macros`: Standalone Bean accessors, constructors, `Builder`, JSR 303-inspired `Validate` (with inline Gregorian/leap-year date validation), and `#[business_template]` (`default-features = false` strips all UI template macros for non-UI projects).

---

## Architecture

```mermaid
flowchart TB
  APP["Application Layer: apex-app (Navigator / Store / AppBus / Commands / Workspace / I18n / PluginHost / HostDriver)"]
  TOOLS["Tooling & QA: apex-cli | apex-inspector | apex-test"]
  SPECIAL["Domain Kernels: apex-editor | apex-markdown | apex-terminal | apex-canvas"]
  COMP["Widgets & Virtualization: apex-components (40+ Base+Recipe / Overlay / Form / ConfigProvider) | apex-virtual"]
  RT["Runtime Orchestration: apex-runtime (ViewHost / HeadlessWindow / Animation / Keymap / AccessKit / TaskScope / Snapshot)"]
  FOUND["Core Engine: apex-reactive | apex-layout | apex-text | apex-scene | apex-assets"]
  RENDER["Rendering & Platform: apex-render (wgpu) | apex-software (CPU) | apex-platform (winit/a11y/clipboard) | apex-macos (Notch bridge)"]
  BASE["Generic Foundations: apex-core | apex-log (0 deps) | apex-macros (Generic Bean/Validate + UI DSL)"]

  APP --> SPECIAL
  APP --> COMP
  TOOLS --> RT
  SPECIAL --> COMP
  COMP --> RT
  RT --> FOUND
  FOUND --> RENDER
  RENDER --> BASE
```

---

## Workspace Crates (23 Modules)

Every crate ships with its own dedicated `README.md` documenting purpose, APIs, examples, behavior, and verification commands:

| Layer | Crate | Summary | Docs |
| --- | --- | --- | --- |
| Foundation | `apex-core` | Positive-area `Rect`, `Point`, `PhysicalSize`, sRGB/linear `Color`, generational `NodeId` | [README](crates/apex-core/README.md) |
| Foundation | `apex-log` | **Zero-dependency** structured logging, static callsites, TLS spans, cross-thread `trace_id`, redaction, bounded `AsyncSink` | [README](crates/apex-log/README.md) |
| Foundation | `apex-macros` | Generic Bean/Builder/Validate/`#[business_template]` macros + UI `view!`/`style!`/`#[component]` | [README](crates/apex-macros/README.md) |
| Core Engine | `apex-reactive` | Single-thread fine-grained reactive graph (`Signal`/`Computed`/`Effect`/`Owner`) with prioritized bounded flushing | [README](crates/apex-reactive/README.md) |
| Core Engine | `apex-layout` | Retained Taffy Flex/Grid/Block layout tree, cached intrinsic measurement, RTL & pixel snapping | [README](crates/apex-layout/README.md) |
| Core Engine | `apex-text` | Parley complex-script shaping + Swash A8 glyph atlas with high-hit LRU caches | [README](crates/apex-text/README.md) |
| Core Engine | `apex-scene` | Backend-agnostic retained scene graph, layer/clip traversal, SDF `Quad` and `Bitmap`/`ImageQuad` | [README](crates/apex-scene/README.md) |
| Core Engine | `apex-assets` | Bounded PNG / JPEG / WebP / GIF static image decoding (≤32 MiB / ≤4096 px) | [README](crates/apex-assets/README.md) |
| Core Engine | `apex-virtual` | Fenwick-tree dynamic `SizeTable`, `KeyedAnchor` reorder stability, and pinned `ColumnLayout` | [README](crates/apex-virtual/README.md) |
| Render/OS | `apex-render` | `wgpu` instanced SDF compositor, incremental range uploads, 2-frame backpressure & device-loss recovery | [README](crates/apex-render/README.md) |
| Render/OS | `apex-software` | Deterministic CPU framebuffer & SDF/bitmap rasterizer for headless tests and fallback | [README](crates/apex-software/README.md) |
| Render/OS | `apex-platform` | Desktop window/event loop, clipboard, AccessKit bridge & transparent/floating/passthrough contracts | [README](crates/apex-platform/README.md) |
| Render/OS | `apex-macos` | macOS Notch geometry, single-topology Bezier contour, spring controller, progressive blur & material fallback | [README](crates/apex-macos/README.md) |
| UI/Runtime | `apex-components` | Retained element tree, pointer routing/focus traps, `ConfigProvider`, `OverlayRoot`, `FormModel`, virtualization & 40+ controls | [README](crates/apex-components/README.md) |
| UI/Runtime | `apex-runtime` | Desktop & headless frame orchestration, on-demand animations, keymaps, `TaskScope`, hot-reload snapshots & a11y | [README](crates/apex-runtime/README.md) |
| Domain | `apex-editor` | 4 KiB COW `Rope` (1M-line tested), `ChangeSet` map/compose/invert, `DecorationSet`, multi-cursor & IME | [README](crates/apex-editor/README.md) |
| Domain | `apex-markdown` | Streaming-equivalent `StreamParser`, KaTeX math box layout, flowchart DAG layout & HTML/SVG/URL sanitizer | [README](crates/apex-markdown/README.md) |
| Domain | `apex-terminal` | 12-byte `Cell` + sparse side table, circular scrollback, alt screen, VT/ANSI parser & input codecs | [README](crates/apex-terminal/README.md) |
| Domain | `apex-canvas` | Adaptive Bezier flattening, ear-clipping tessellation, spatial hit testing, undo/redo, charts & safe SVG I/O | [README](crates/apex-canvas/README.md) |
| Tooling | `apex-test` | Headless `Harness`, `ManualClock`, `SceneQuery`, and masked tolerance golden-image diff | [README](crates/apex-test/README.md) |
| Tooling | `apex-inspector` | Scene/paint-order snapshots, frame-drop/overflow/overdraw locators & embeddable panel | [README](crates/apex-inspector/README.md) |
| Tooling | `apex-cli` | `apex` CLI: `init`, 3-platform `package`, SHA-256 `sign`/`verify`, delta `update`, dev snapshots & `bench` gate | [README](crates/apex-cli/README.md) |
| App/Eco | `apex-app` | `Navigator`, `Store`, `AppBus`, `CommandRegistry`, `WorkspaceManager`, `I18n`, `SettingsStore`, `PluginHost` & `HostDriver` | [README](crates/apex-app/README.md) |

---

## Quick Start

### Prerequisites

- Rust toolchain pinned in [`rust-toolchain.toml`](rust-toolchain.toml) (`1.96.1`, Edition `2024`).

### Workspace Verification

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-targets --all-features
cargo test --workspace --doc --all-features
cargo doc --workspace --no-deps --all-features
```

### Running Examples & Full Applications

```sh
# 1. Core window & zero-idle verification (--gpu / --software / --headless / --idle-check)
cargo run -p apex-runtime --example hello -- --headless
cargo run -p apex-runtime --example static_cards -- --check-gpu

# 2. 40+ Base+Recipe widget catalog
cargo run -p apex-runtime --example catalog -- --headless

# 3. 100k-row virtual table & 1B-cell 2D virtual grid
cargo run -p apex-runtime --example virtual_table
cargo run -p apex-runtime --example virtual_grid

# 4. Real App #1: Multi-Document Markdown Studio
cargo run -p apex-app --example markdown_studio -- --headless

# 5. Real App #2: System Telemetry & Terminal Ops Console
cargo run -p apex-app --example ops_console -- --headless

# 6. CLI tooling & performance regression gate
cargo run -p apex-cli -- --help
cargo run -p apex-cli -- bench
```

---

## Cross-Platform Verification Matrix

All entries below reflect live command executions on real target environments (remaining hardware/certificate-gated items are transparently tracked in [`crates/apex-runtime/README.md`](crates/apex-runtime/README.md)):

| Platform | Verified Environment | `fmt` & `clippy -D warnings` | Tests & Doctests | Headless Apps & CLI Gate |
| --- | --- | --- | --- | --- |
| **Windows** | Windows 11 x86_64 · `rustc 1.96.1` · RTX 4060 DX12 | 23 crates · 0 warnings | All 23 crates unit/integration/doctests pass | `hello`, `catalog`, `markdown_studio`, `ops_console`, `apex bench` pass; 1080p GPU p50 `0.165 ms` / p99 `0.692 ms` |
| **Linux** | Ubuntu `7.0.0-44-generic` x86_64 VM & Ubuntu 26.04 · `rustc 1.96.1` | 23 crates · 0 warnings | All 23 crates unit/integration/doctests pass | All headless apps (`hello` first frame `8.1 µs`) & `apex bench` pass; AT-SPI accessibility verified |
| **macOS** | macOS Darwin `25.6.0` x86_64 VM · `rustc 1.96.1` | 23 crates · 0 warnings | All 23 crates (including native `target_os = "macos"` `apex-macos`) pass | All headless apps (`hello` first frame `18.6 µs`) & `apex bench` pass |

---

## Engineering & Security Standards

- Strict adherence to [`docs/Rust编码规范.md`](docs/Rust编码规范.md) and root [`Cargo.toml`](Cargo.toml) lints:
  - 22 crates strictly enforce `#![forbid(unsafe_code)]`; only the isolated platform bridge `apex-macos` uses `unsafe_code = "deny"`.
  - Workspace-wide `deny` on `missing_docs`, `unwrap_used`, `expect_used`, `panic`, `todo`, `print_stdout`, and `print_stderr`.
  - Facade-only `lib.rs` across all library crates; thin `main.rs` (≤ 50 lines) in `apex-cli`.
  - All external SVG/HTML/URL inputs are sanitized in `apex-markdown`; sensitive log values are masked via `apex_log::redact()`.

---

## Documentation Index

- [`docs/APEX.md`](docs/APEX.md): Full requirements, blueprint, system design, application-driven gaps, 40+ reference REAs, macro contracts, and `apex-log` design
- [`docs/notch.md`](docs/notch.md): Token Monitor Notch reverse-engineering analysis and Apex implementation plan
- [`docs/logging-libs.md`](docs/logging-libs.md): `log4rs` / `tracing` / `tklog` source REA and microbenchmarks
- [`docs/Rust编码规范.md`](docs/Rust编码规范.md): Rust engineering, layering, ownership, async, macro, and delivery checklist standards
- [`crates/apex-runtime/README.md`](crates/apex-runtime/README.md): Detailed M0–M7 verification ledger and benchmark records
