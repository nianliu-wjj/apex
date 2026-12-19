//! Selector parsing, attribute operators, pseudo states and ancestor/sibling combinators.

use apex::components::css::{Selector, Specificity, StyleNode};

#[test]
fn attribute_operators_match_and_missing_attributes_do_not()
-> Result<(), Box<dyn std::error::Error>> {
    let node = StyleNode::new("BUTTON")
        .with_id("save")
        .with_class("primary")
        .with_attr("data-name", "prefix-middle-suffix");
    for query in [
        "button",
        "*",
        "#save",
        ".primary",
        "[data-name]",
        "[data-name='prefix-middle-suffix']",
        "[data-name^='prefix']",
        "[data-name$='suffix']",
        "[data-name*='middle']",
    ] {
        assert!(
            Selector::parse_list(query)?[0].matches(&node, &[], None),
            "{query}"
        );
    }
    for query in [
        "text",
        "#other",
        ".secondary",
        "[missing]",
        "[data-name='no']",
        "[data-name^='no']",
        "[data-name$='no']",
        "[data-name*='no']",
    ] {
        assert!(
            !Selector::parse_list(query)?[0].matches(&node, &[], None),
            "{query}"
        );
    }
    let selectors =
        Selector::parse_list("button#save.primary[data-name]:hover, [data-name='a,b']")?;
    assert_eq!(selectors.len(), 2);
    assert_eq!(selectors[0].specificity(), Specificity::with_all(1, 3, 1));
    Ok(())
}

#[test]
fn every_pseudo_class_matches_only_its_active_state() -> Result<(), Box<dyn std::error::Error>> {
    let active = StyleNode::new("button")
        .with_hover(true)
        .with_active(true)
        .with_focus(true)
        .with_disabled(true)
        .with_checked(true)
        .with_sibling_position(0, 1);
    let idle = StyleNode::new("button").with_sibling_position(1, 3);
    for pseudo in [
        "hover",
        "active",
        "focus",
        "disabled",
        "checked",
        "first-child",
        "last-child",
    ] {
        let selector = &Selector::parse_list(&format!("button:{pseudo}"))?[0];
        assert!(selector.matches(&active, &[], None));
        assert!(!selector.matches(&idle, &[], None));
    }
    let zero = StyleNode::new("button").with_sibling_position(0, 0);
    assert!(!Selector::parse_list(":last-child")?[0].matches(&zero, &[], None));
    Ok(())
}

#[test]
fn descendant_child_and_adjacent_sibling_require_correct_relationships()
-> Result<(), Box<dyn std::error::Error>> {
    let root = StyleNode::new("root");
    let parent = StyleNode::new("section");
    let sibling = StyleNode::new("header");
    let node = StyleNode::new("button");
    assert!(Selector::parse_list("root button")?[0].matches(&node, &[&root, &parent], None));
    assert!(Selector::parse_list("root > section > button")?[0].matches(
        &node,
        &[&root, &parent],
        None
    ));
    assert!(!Selector::parse_list("root > button")?[0].matches(&node, &[&root, &parent], None));
    assert!(Selector::parse_list("header + button")?[0].matches(
        &node,
        &[&root, &parent],
        Some(&sibling)
    ));
    assert!(!Selector::parse_list("header + button")?[0].matches(&node, &[&root, &parent], None));
    assert!(!Selector::parse_list("root button")?[0].matches(&node, &[], None));
    assert!(!Selector::parse_list("section > button")?[0].matches(&node, &[], None));
    Ok(())
}

#[test]
fn malformed_selector_syntax_is_rejected() {
    for input in ["", ", ,", "#", ".", "[]", "[unclosed", ":unknown", "中文"] {
        assert!(Selector::parse_list(input).is_err(), "{input}");
    }
    // `button ~ text` was previously rejected because the general sibling combinator was
    // unsupported. W3C Selectors Level 4 support made it legal, so the rejection list no
    // longer contains it; the positive behavior is covered by `css_selectors_l4.rs`.
}
