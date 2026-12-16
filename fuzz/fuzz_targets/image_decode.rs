#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let _ = apex_assets::decode_bitmap(data);
    let _ = apex_assets::decode_animated(data);
});
