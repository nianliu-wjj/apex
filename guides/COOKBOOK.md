# Apex 实战配方手册（COOKBOOK）

## 1. 运行时 CSS 样式引擎接线

```rust
use apex_components::css::StyleEngine;
use apex_components::{Element, Ui};

let engine = StyleEngine::parse(".card { padding: 12px; background: #1e293b; } .card:hover { background: #334155; }")?;
ui.set_style_engine(Some(engine));
ui.set_view(&mut scene, Element::text("Hello").classes("card"))?;
```

优先级：`链式 / 内联 API > StyleEngine 作者 CSS > Utility 原子类 > 主题 Token 默认`。

## 2. 多语言与组件文案覆写

```rust
use apex_components::{ConfigOverrides, UiConfig};

let cfg = UiConfig::merge(
    &UiConfig::default(),
    &ConfigOverrides::default().locale("zh-CN"),
)
.with_text("save", "立刻保存");
assert_eq!(cfg.text("save"), "立刻保存");
```

## 3. 保留树与局部私有状态（`Ui::local`）

使用 `ui.local::<MyState>("panel.counter", MyState::default)` 在多次重建之间保持组件私有状态，并在帧末通过 `ui.gc_locals()` 回收超过宽限帧未访问的状态槽。

## 4. 安全与加密配置持久化

使用 `apex_app::SettingsStore` 的 `save_encrypted` / `load_encrypted`（ChaCha20-Poly1305 + 随机 nonce），外部由系统密钥链或安全存储注入 32 字节主密钥，切勿落盘明文密钥。
