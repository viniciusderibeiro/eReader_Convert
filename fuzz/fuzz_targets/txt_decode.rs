#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok((text, _)) = ereader_core::txt::decode(data) {
        let _ = ereader_core::txt::paragraphs(&text);
    }
});
