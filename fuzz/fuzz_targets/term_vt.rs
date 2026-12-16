#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let mut model = apex_terminal::TerminalModel::new(80, 24, 128);
    model.feed(data);
    if let Ok(text) = std::str::from_utf8(data) {
        let _ = apex_terminal::decode_sixel_rgba(text);
    }
});
