#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let limits = ereader_core::Limits { max_render_dimension: 2000, ..Default::default() };
    let _ = ereader_core::xtc::page::decode(data, &limits);
});
