//! W3C Selectors Level 4 高级选择器（`:is()` / `:where()` / `:not()` / `:has()` /
//! `:nth-child(An+B)` / `:nth-last-child()` / `~` 通用兄弟 / `:focus-visible` / `:focus-within`）
//! 及特异性规则回归测试。

use apex::components::css::{Selector, Specificity, StyleNode};

#[test]
fn functional_pseudos_specificity_follows_selectors_level_4()
-> Result<(), Box<dyn std::error::Error>> {
    // :where() 始终贡献 (0, 0, 0) 特异性。
    let where_sel = Selector::parse_list("div:where(#hero, .card.active)")?[0].clone();
    assert_eq!(where_sel.specificity(), Specificity::with_all(0, 0, 1));

    // :is() / :not() / :has() 取参数列表中特异性最高项。
    let is_sel = Selector::parse_list("div:is(#hero, .card)")?[0].clone();
    assert_eq!(is_sel.specificity(), Specificity::with_all(1, 0, 1));

    let not_sel = Selector::parse_list("button:not(.ghost, .disabled)")?[0].clone();
    assert_eq!(not_sel.specificity(), Specificity::with_all(0, 1, 1));

    let has_sel = Selector::parse_list("section:has(> #badge.urgent)")?[0].clone();
    assert_eq!(has_sel.specificity(), Specificity::with_all(1, 1, 1));
    Ok(())
}

#[test]
fn is_where_not_has_and_general_sibling_match_accurately() -> Result<(), Box<dyn std::error::Error>>
{
    let badge = StyleNode::new("span").with_id("badge").with_class("urgent");
    let input = StyleNode::new("input").with_focus(true);
    let card = StyleNode::new("div")
        .with_class("card")
        .with_children(vec![badge, input]);

    // :has() 与 :focus-within
    let has_urgent = Selector::parse_list("div.card:has(.urgent)")?[0].clone();
    assert!(has_urgent.matches(&card, &[], None));
    let has_missing = Selector::parse_list("div.card:has(.missing)")?[0].clone();
    assert!(!has_missing.matches(&card, &[], None));
    let focus_within = Selector::parse_list("div:focus-within")?[0].clone();
    assert!(focus_within.matches(&card, &[], None));

    // :is() / :where() / :not()
    let btn_primary = StyleNode::new("button").with_class("primary");
    let btn_disabled = StyleNode::new("button")
        .with_class("primary")
        .with_disabled(true);
    let interactive = Selector::parse_list(":is(button, a).primary:not(:disabled)")?[0].clone();
    assert!(interactive.matches(&btn_primary, &[], None));
    assert!(!interactive.matches(&btn_disabled, &[], None));

    // ~ 通用兄弟组合子（跨过中间节点匹配）
    let h1 = StyleNode::new("h1").with_class("lead");
    let hr = StyleNode::new("hr");
    let p = StyleNode::new("p").with_prev_siblings(vec![h1, hr]);
    let general_sib = Selector::parse_list("h1.lead ~ p")?[0].clone();
    assert!(general_sib.matches(&p, &[], None));
    let adj_sib = Selector::parse_list("h1.lead + p")?[0].clone();
    assert!(!adj_sib.matches(&p, &[], None));
    Ok(())
}

#[test]
fn nth_child_and_nth_last_child_cover_an_plus_b_syntax() -> Result<(), Box<dyn std::error::Error>> {
    let odd = Selector::parse_list("li:nth-child(odd)")?[0].clone();
    let even = Selector::parse_list("li:nth-child(2n)")?[0].clone();
    let first_three = Selector::parse_list("li:nth-child(-n + 3)")?[0].clone();
    let second_last = Selector::parse_list("li:nth-last-child(2)")?[0].clone();
    let only = Selector::parse_list("li:only-child")?[0].clone();

    let count = 6;
    for idx in 0..count {
        let li = StyleNode::new("li").with_sibling_position(idx, count);
        let pos = idx + 1;
        assert_eq!(odd.matches(&li, &[], None), pos % 2 == 1, "pos={pos}");
        assert_eq!(even.matches(&li, &[], None), pos % 2 == 0, "pos={pos}");
        assert_eq!(first_three.matches(&li, &[], None), pos <= 3, "pos={pos}");
        assert_eq!(second_last.matches(&li, &[], None), pos == 5, "pos={pos}");
        assert!(!only.matches(&li, &[], None));
    }
    let single = StyleNode::new("li").with_sibling_position(0, 1);
    assert!(only.matches(&single, &[], None));
    Ok(())
}
