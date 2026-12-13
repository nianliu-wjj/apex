import subprocess
import sys
import textwrap

test = textwrap.dedent(
    r'''
    use apex_components::css::{Selector, StyleNode};

    fn main() {
        let list = Selector::parse_list(":is(button, a).primary")
            .expect("parse :is(button, a).primary");
        println!("selectors={}", list.len());
        let sel = &list[0];
        let primary = StyleNode::new("button").with_class("primary");
        let plain = StyleNode::new("button");
        println!("primary matches = {}", sel.matches(&primary, &[], None));
        println!("plain matches   = {}", sel.matches(&plain, &[], None));

        let list2 = Selector::parse_list(".primary")
            .expect("parse .primary");
        println!(".primary on primary = {}", list2[0].matches(&primary, &[], None));

        let list3 = Selector::parse_list(":is(button, a)")
            .expect("parse :is(button, a)");
        println!(":is only on primary = {}", list3[0].matches(&primary, &[], None));
        println!(":is only on plain   = {}", list3[0].matches(&plain, &[], None));
    }
    '''
)
open(r"D:\apex\output\probe_is.rs", "w", encoding="utf-8").write(test)
print("written")
