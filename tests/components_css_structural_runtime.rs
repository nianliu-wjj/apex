//! Jalium CSS 高级选择器接线回归测试：确认运行时 `StyleEngine` 能消费 W3C Selectors
//! Level 4 的结构选择器（组合子、`:has()`、`:nth-child()`、`:is()`、`:not()`），
//! 而扁平入口 `resolve_for` 保持原有行为。

use apex::components::css::{StyleEngine, StyleNode};

const RED: &str = "#ff0000";
const GREEN: &str = "#00ff00";
const BLUE: &str = "#0000ff";

#[test]
fn flat_entry_keeps_working_for_simple_tag_and_class_rules()
-> Result<(), Box<dyn std::error::Error>> {
    let engine = StyleEngine::parse(&format!(".card {{ color: {RED}; }}"))?;
    let resolved = engine.resolve_for("div", &["card"], false, false, false);
    assert!(resolved.color().is_some());
    // 未命中的类不产生颜色。
    let miss = engine.resolve_for("div", &["other"], false, false, false);
    assert!(miss.color().is_none());
    Ok(())
}

#[test]
fn descendant_combinator_requires_the_ancestor_chain() -> Result<(), Box<dyn std::error::Error>> {
    let engine = StyleEngine::parse(&format!("nav button {{ color: {GREEN}; }}"))?;
    let nav = StyleNode::new("nav");
    let button = StyleNode::new("button");
    let other = StyleNode::new("section");

    // 有 nav 祖先时命中。
    let hit = engine.resolve_node(&button, &[&nav], None);
    assert_eq!(
        hit.color(),
        engine.resolve_node(&button, &[&nav], None).color()
    );
    assert!(hit.color().is_some());
    // 祖先不匹配时不命中。
    let miss = engine.resolve_node(&button, &[&other], None);
    assert!(miss.color().is_none());
    // 无祖先时同样不命中。
    assert!(engine.resolve_node(&button, &[], None).color().is_none());
    Ok(())
}

#[test]
fn child_combinator_rejects_a_non_direct_ancestor() -> Result<(), Box<dyn std::error::Error>> {
    let engine = StyleEngine::parse(&format!("ul > li {{ color: {BLUE}; }}"))?;
    let ul = StyleNode::new("ul");
    let div = StyleNode::new("div");
    let li = StyleNode::new("li");

    // `ancestors` 按 root -> parent 顺序：末位是直接父级。
    // 直接父级为 ul 时命中。
    assert!(engine.resolve_node(&li, &[&ul], None).color().is_some());
    // div 在 ul 之上、ul 仍是直接父级时同样命中。
    assert!(
        engine
            .resolve_node(&li, &[&div, &ul], None)
            .color()
            .is_some()
    );
    // 直接父级是 div（ul 只是祖父）时不命中。
    assert!(
        engine
            .resolve_node(&li, &[&ul, &div], None)
            .color()
            .is_none()
    );
    Ok(())
}

#[test]
fn has_pseudo_selector_uses_child_nodes() -> Result<(), Box<dyn std::error::Error>> {
    let engine = StyleEngine::parse(&format!(".card:has(.badge) {{ color: {RED}; }}"))?;
    let badge = StyleNode::new("span").with_class("badge");
    let with_badge = StyleNode::new("div")
        .with_class("card")
        .with_children(vec![badge]);
    let without = StyleNode::new("div")
        .with_class("card")
        .with_children(Vec::new());

    assert!(
        engine
            .resolve_node(&with_badge, &[], None)
            .color()
            .is_some()
    );
    assert!(engine.resolve_node(&without, &[], None).color().is_none());
    Ok(())
}

#[test]
fn nth_child_and_general_sibling_are_honoured() -> Result<(), Box<dyn std::error::Error>> {
    let engine = StyleEngine::parse(&format!(
        "li:nth-child(2) {{ color: {GREEN}; }} h1 ~ p {{ color: {BLUE}; }}"
    ))?;
    // 第二个 li 命中 :nth-child(2)。
    let second = StyleNode::new("li").with_sibling_position(1, 3);
    let first = StyleNode::new("li").with_sibling_position(0, 3);
    assert!(engine.resolve_node(&second, &[], None).color().is_some());
    assert!(engine.resolve_node(&first, &[], None).color().is_none());

    // h1 ~ p 需要前置兄弟链。
    let h1 = StyleNode::new("h1");
    let hr = StyleNode::new("hr");
    let p = StyleNode::new("p").with_prev_siblings(vec![h1, hr]);
    let result = engine.resolve_node(&p, &[], None);
    assert!(result.color().is_some());
    // 没有 h1 兄弟时不命中。
    let lone = StyleNode::new("p");
    assert!(engine.resolve_node(&lone, &[], None).color().is_none());
    Ok(())
}

#[test]
fn is_where_and_not_pseudo_classes_are_evaluated() -> Result<(), Box<dyn std::error::Error>> {
    let engine = StyleEngine::parse(&format!(
        ":is(button, a).primary {{ color: {RED}; }} button:not(.primary) {{ color: {GREEN}; }}"
    ))?;
    let primary_button = StyleNode::new("button").with_class("primary");
    let plain_button = StyleNode::new("button");

    // is(button, a).primary 命中首个。
    let hit = engine.resolve_node(&primary_button, &[], None);
    assert!(hit.color().is_some());
    // not(.primary) 命中后者而非前者。
    let other = engine.resolve_node(&plain_button, &[], None);
    assert!(other.color().is_some());
    assert_ne!(
        hit.color(),
        other.color(),
        "two rules must resolve differently"
    );
    Ok(())
}

#[test]
fn structural_selectors_are_flagged_and_flat_rules_are_not()
-> Result<(), Box<dyn std::error::Error>> {
    let structural = StyleEngine::parse(&format!(".a:has(.b) {{ color: {RED}; }}"))?;
    let flat = StyleEngine::parse(&format!(".a {{ color: {RED}; }}"))?;
    // 结构引擎对无子节点的 .a 不命中；扁平引擎命中。
    let node = StyleNode::new("div").with_class("a");
    assert!(structural.resolve_node(&node, &[], None).color().is_none());
    assert!(flat.resolve_node(&node, &[], None).color().is_some());
    Ok(())
}

#[test]
fn selector_is_structural_reports_dependencies() -> Result<(), Box<dyn std::error::Error>> {
    use apex::components::css::Selector;
    let flat = Selector::parse_list(".card")?[0].clone();
    assert!(!flat.is_structural());
    for source in [
        "nav button",
        "ul > li",
        "a + b",
        "a ~ b",
        ".x:has(.y)",
        "li:nth-child(2)",
        ":is(a, b)",
        ":where(a)",
        "a:not(.b)",
        ".x:focus-within",
    ] {
        let selector = Selector::parse_list(source)?[0].clone();
        assert!(selector.is_structural(), "{source} must be structural");
    }
    // :hover 与 :disabled 不需要祖先/兄弟/子节点信息。
    assert!(!Selector::parse_list("button:hover")?[0].is_structural());
    assert!(!Selector::parse_list("button:disabled")?[0].is_structural());
    Ok(())
}
