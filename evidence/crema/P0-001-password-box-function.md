# P0-001 · PasswordBox 功能

ID: L1/PasswordBox/function

实现: `crates/apex-components/src/widgets/inputs.rs:38`（受控模型、专用视图、显隐与提交）；`crates/apex-components/src/edit.rs:236`（按字素掩码、编辑几何、IME）；`crates/apex-runtime/src/accessibility.rs:192`（密码角色，隐藏值和文本运行）。

复现: 在 Apex 仓库、Rust 1.96.1 执行 `cargo test --locked -p apex-components -p apex-runtime -p apex-platform -p apex-text --all-targets --all-features password`。

结果: Windows 11 x86_64 与 WSL2 Ubuntu 26.04 x86_64 上下列前六项均通过；第七项单独在 WSL2 复跑通过。未加过滤的四 crate 套件：Windows 297 通过、0 失败、1 忽略；WSL2 296 通过、0 失败。

| Apex 测试 | 验证 |
| --- | --- |
| `password_mask_maps_graphemes_and_never_shapes_preedit_plaintext` | 组合字符和 ZWJ 序列的掩码映射；IME 预编辑不把原文交给排版 |
| `password_caps_hint_observes_only_matching_ascii_letter_case` | 只从可比的字母输入观察 Caps Lock，不用死键或快捷键猜测 |
| `password_allows_paste_but_never_copy_or_cut_even_while_revealed` | 允许粘贴；显隐两态都不会从剪贴板命令复制或剪切密码 |
| `password_submit_and_reveal_keep_the_controlled_value_and_focus` | 提交只发生一次；IME 组合期间不提交；显隐保持受控值 |
| `password_role_caps_hint_and_toggle_never_publish_the_value` | AccessKit 投影为密码输入，保留名称、提示和显隐状态，不发布值或 TextRun |
| `password_software_projection_masks_equal_grapheme_counts_and_preserves_rtl` | 默认掩码、同字素数的像素一致、显示后重掩码、RTL、空值、单行/长度限制、禁用 |
| `password_reveal_shapes_do_not_read_or_populate_the_text_layout_cache` | 显式显示的排版不读写文本布局缓存 |

范围：仅功能格。实际系统 IME、辅助技术、GPU 与四主题黄金图未实测；本行不替代视觉、交互、键盘或 a11y 验收。Winit 不提供跨平台的初始 Caps Lock 位；第一次可靠键盘观测前不提示，窗口失焦后重新观测。向宿主请求密码 IME 用途，但 Winit 的该用途提示只在 Wayland 实现。显隐与控件本身的编辑历史不会擦除应用内存中的密码。
