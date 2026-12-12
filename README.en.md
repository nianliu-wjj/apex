# Apex — Native Cross-Platform Rust GPU UI Framework

[简体中文](README.md) | English

**Full functionality and performance acceptance remain incomplete; consecutive whole-scope passes: 0/3.** See the [acceptance ledger](evidence/parity/README.md) for the ten frameworks, component ecosystem, implemented subsets, raw failures and remaining gaps. Development continues to support Windows, macOS and Linux. New changes in this round are tested on Windows; other systems will be tested later. The current display is 165 Hz, so physical 180 Hz acceptance remains unpassed.

MirUI Q48.16 `Fixed64` now has Windows debug/release boundary tests and a compile-fail doctest for its private field. Original proposals, independent review and actual execution records are retained in the [stage evidence](evidence/parity/mirui/fixed64-windows/README.md). Full MirUI acceptance remains incomplete.

**Apex = Retained Scene Graph + Fine-Grained Reactivity + Vue-Style Declarative Authoring + Custom SDF GPU Compositor (`wgpu`) + Deterministic Software Fallback + Native Windows / Linux / macOS Desktop Integration.**

Apex is neither a WebView shell nor a rebuild-every-frame immediate-mode toolkit. It is a production-oriented Rust UI framework designed for demanding desktop applications—multi-document code/Markdown editors, floating telemetry HUDs, terminal workbenches, and enterprise consoles. The workspace consists of **23 modular crates**, enforcing `#![forbid(unsafe_code)]` across all 22 core/application crates (with `unsafe_code = "deny"` restricted exclusively to the isolated platform bridge `apex-macos`), `missing_docs = "deny"`, and zero `unwrap`/`expect`/`panic`.

---

## Key Capabilities

- **On-Demand Scheduling, Zero Idle Frames & 120–180 Hz High-Refresh Runtime**: Event-driven loops emit `0` frames and `0` GPU submits while idle; fixed-deadline `FramePacer`, `RedrawGate`, `LayoutCache`, `RenderSurface`, dynamic multi-window `run_multi_dynamic`/`MultiWindowControl`, `AutoNoVsync`, and 120/144/165/180 Hz `RefreshTier`/`BenchGate` verification.
- **Pixel-Consistent Dual Backends & Unified GPU Vector Stroke/AA Pipeline**: `apex-render` (`wgpu` Metal/D3D12/Vulkan instanced SDF pipeline, unified GPU fill + Miter/Bevel/Round stroke analytic-AA `path.wgsl` pipeline, 64 MiB LRU `ResidencyCache` with frame-fenced deferred drops, `GpuRecoveryMachine`, `TIMESTAMP_QUERY` per-pass timing, `Premultiplied` alpha) and `apex-software` (opaque/premultiplied CPU rasterizer + 16×16 tile `DamageTracker`) stay within `±3/255` at 150% DPI.
- **Complete CSS Engine, Time-Budgeted Reactivity & Pure-Safe HotSwap**: `apex_components::css` implements selectors/combinators/pseudo-classes/attributes, W3C specificity & `!important` cascade, inheritance & `--var`/`var()`, `@media` queries, and `@keyframes` animations; `Signal`/`Computed`/`Effect`/`Owner` support cross-frame budgeted flushing; paired with `view!`/`style!`/`#[component]`, `ErrorBoundary`, RTL inheritance, `StyleTransition`/`FlipAnimator`/`PresenceList`, and zero-`unsafe` ABI-versioned state-preserving `HotSwapCoordinator`.
- **Large-Scale Virtualization, dnd-kit Drag & Drop & 40+ Widgets**: Fenwick-tree dynamic virtualization with `KeyedAnchor`, virtual table sorting/filtering/column resize, and in-place virtual tree updates; full `dnd-kit`-style drag-and-drop & optimistic sorting (`apex_runtime::dnd`); `PressableState`, `RovingFocus`, `FocusRingSpec`, WCAG 2.1 contrast checks, `ToastState`/`toast_host`, and 40+ Base+Recipe controls.
- **Domain Kernels, Color Emoji, Subpixel Text & Animated Images**: Million-line COW `Rope` editor (`apex-editor`), line-mapped `apex-markdown` (active decorations, `canonicalize` asset allowlist, KaTeX, sanitizer), 12B `Cell` terminal (`apex-terminal`: stable line IDs, OSC 8/52, image anchors, regex search, bounded `TerminalPump`/`PipeSession`), `apex-canvas`; COLR/CBDT color glyph pages & 4-phase subpixel-x in `apex-text`; animated GIF/WebP & `AsyncImageDecoder` in `apex-assets`.
- **Native Desktop Services, macOS Notch & Mobile/Web Host Delivery Bridges**: `apex-platform` provides `PlatformCapabilities`, `NativeServices` (`rfd` dialogs & injection-safe notifications), `NativeShell` (macOS/Windows `muda` menus, `tray-icon`, `global-hotkey`), multi-MIME `DragDataTransfer`, and `HeadlessServices`; `apex-macos` delivers single-topology Bezier notch contours & material fallback; `apex-app` ships Web (`rAF` + Canvas2D/WebGPU RGBA8 export), iOS (`CADisplayLink`), and Android (`Choreographer`) bridges with `SafeAreaInsets`, `SoftKeyboardState`, and multi-touch gesture recognition.
- **Production App Shell, Zero External `pub` Struct Fields & Full Tooling**: `apex-app` delivers ChaCha20-Poly1305 encrypted `SettingsStore`, strict-parity `I18n` with RTL `U+200F`, 64 MiB-capped binary IPC framing, `SavedLayout` pruning + `RecoveryStore`/`DocumentHost`, `SingleInstanceGate`, and `StartupFlags`; all 23 crates enforce zero external `pub` struct fields backed by `apex-macros` (`Getter`/`Setter`/`AllArgsConstructor`/`Builder`/`Validate`/`ToString`) and verified by an automated workspace guard test; paired with `apex-inspector` (240-frame `FrameProfiler`, Chrome Tracing, replay, 3-panel UI) and `apex-cli` (full subcommands, live bench, CI/`deny.toml`/`audit.toml`).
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

The desktop Workbench and window examples default to software rendering without initializing a GPU device. Pass `--gpu` to use hardware acceleration.

```sh
# 1. Core window & zero-idle verification (--gpu / --software / --headless / --idle-check)
cargo run -p apex-runtime --example hello -- --headless
cargo run -p apex-runtime --example static_cards -- --check-gpu

# 2. 40+ Base+Recipe widget catalog
cargo run -p apex-runtime --example catalog -- --headless

# 3. 100k-row virtual table & 1B-cell 2D virtual grid
cargo run -p apex-runtime --example virtual_table
cargo run -p apex-runtime --example virtual_grid

# 4. Full Applications & Platform Smoke Examples
cargo run -p apex-app --example markdown_studio -- --headless
cargo run -p apex-app --example ops_console -- --headless
cargo run -p apex-app --example markdown_viewer -- --headless
cargo run -p apex-app --example notes -- --headless
cargo run -p apex-app --example settings_panel -- --headless

# 5. CLI Tooling & Live Headless Performance Gate
cargo run -p apex-cli -- --help
cargo run -p apex-cli -- bench --json
```

---

## Cross-Platform Verification Matrix

The table retains historical environments and results from existing documentation; it does not certify the current source on all three platforms. The [acceptance ledger](evidence/parity/README.md) records actual Windows commands, frozen source identities and failures from this round. New changes have not yet received native macOS/Linux testing.

| Platform | Verified Environment | `fmt` & `clippy -D warnings` | Tests & Doctests | Headless Apps & CLI Gate |
| --- | --- | --- | --- | --- |
| **Windows** | Windows 11 x86_64 · `rustc 1.96.1` · RTX 4060 DX12 | 23 crates · 0 warnings | All 23 crates unit/integration/doctests pass | `hello`, `catalog`, `markdown_studio`, `ops_console`, `apex bench` pass; 1080p GPU p50 `0.165 ms` / p99 `0.692 ms` |
| **Linux** | Ubuntu `7.0.0-44-generic` x86_64 VM & Ubuntu 26.04 · `rustc 1.96.1` | 23 crates · 0 warnings | All 23 crates unit/integration/doctests pass | All headless apps (`hello` first frame `8.1 µs`) & `apex bench` pass; AT-SPI accessibility verified |
| **macOS** | macOS Darwin `25.6.0` x86_64 VM · `rustc 1.96.1` | 23 crates · 0 warnings | All 23 crates (including native `target_os = "macos"` `apex-macos`) pass | All headless apps (`hello` first frame `18.6 µs`) & `apex bench` pass |

---

## Engineering & Security Standards

- Strict adherence to root [`Cargo.toml`](Cargo.toml) lints and [`docs/SECURITY.md`](docs/SECURITY.md):
  - 22 crates strictly enforce `#![forbid(unsafe_code)]`; only the isolated platform bridge `apex-macos` uses `unsafe_code = "deny"`.
  - Workspace-wide `deny` on `missing_docs`, `unwrap_used`, `expect_used`, `panic`, `todo`, `print_stdout`, and `print_stderr`.
  - Facade-only `lib.rs` across all library crates; thin `main.rs` (≤ 50 lines) in `apex-cli`.
  - Sensitive settings use ChaCha20-Poly1305 (`save_encrypted`/`load_encrypted`, random nonce, caller-supplied key never stored); external SVG/HTML/URLs and local asset paths are sanitized and canonicalized in `apex-markdown`; logs use `apex_log::redact()`; supply chain enforced via `deny.toml`, `.cargo/audit.toml`, and `.github/workflows/ci.yml`.

---

## Documentation Index

- [`docs/APEX.md`](docs/APEX.md): Full requirements, blueprint, system design, application-driven gaps, 40+ reference REAs, macro contracts, and `apex-log` design
- [`docs/IMPLEMENTATION.md`](docs/IMPLEMENTATION.md): Architecture internals, UML, high-refresh runtime, interaction primitives, production app shell, and `dnd-kit` drag-and-drop design
- [`docs/SECURITY.md`](docs/SECURITY.md): Supply-chain policy, coding security rules, and encrypted persistence guidance
- [`docs/components.md`](docs/components.md): Component catalog index
- [`docs/PLATFORM_SMOKE.md`](docs/PLATFORM_SMOKE.md): Cross-platform real-hardware smoke checklist
- [`docs/notch.md`](docs/notch.md): Token Monitor Notch reverse-engineering analysis and Apex implementation plan
- [`docs/logging-libs.md`](docs/logging-libs.md): `log4rs` / `tracing` / `tklog` source REA and microbenchmarks
- [`crates/apex-runtime/README.md`](crates/apex-runtime/README.md): Detailed M0–M7 verification ledger and benchmark records
