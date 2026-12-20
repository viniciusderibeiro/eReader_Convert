#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let limits = ereader_core::Limits {
        max_unpacked_bytes: 16 * 1024 * 1024,
        max_render_dimension: 2000,
        ..Default::default()
    };
    let _ = ereader_core::epub::read_from(std::io::Cursor::new(data.to_vec()), &limits);
});
