#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(source) = std::str::from_utf8(data) {
        let default_color = apex_core::Rgba::new(apex_core::Color::rgb(0, 0, 0), 255);
        let _ = apex_canvas::import_svg(source, default_color);
        let _ = apex_canvas::parse_svg_path(source);
    }
});
