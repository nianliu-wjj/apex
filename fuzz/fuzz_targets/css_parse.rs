#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(source) = std::str::from_utf8(data) {
        let _ = apex_components::css::StyleEngine::parse(source);
        let _ = apex_components::css::parse_css_calc(source);
        let _ = apex_components::css::format_css(source);
    }
});
