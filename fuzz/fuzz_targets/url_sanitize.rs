#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(raw) = std::str::from_utf8(data) {
        let _ = apex_markdown::sanitize_url(raw);
        let _ = apex_markdown::sanitize_html_label(raw);
    }
});
