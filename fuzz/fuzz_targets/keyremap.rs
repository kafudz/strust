#![no_main]

use libfuzzer_sys::fuzz_target;
use st_rs::app::parse_key_remaps;
use st_rs::config;

fuzz_target!(|data: &[u8]| {
    let spec = String::from_utf8_lossy(data);
    let map = parse_key_remaps(&spec);
    assert!(map.len() <= config::MAX_KEY_REMAPS);
    for sequence in map.values() {
        assert!(sequence.len() <= config::MAX_KEY_REMAP_BYTES);
        assert!(!sequence.is_empty());
    }
});
