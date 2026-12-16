#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(source) = std::str::from_utf8(data) {
        let _ = apex_markdown::parse_markdown(source);
        let _ = apex_markdown::render_katex_mathml(source);
        let _ = apex_markdown::sanitize_svg(source);
    }
});
