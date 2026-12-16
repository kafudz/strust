#![no_main]

use libfuzzer_sys::fuzz_target;
use strust::config;
use strust::parser::base64_decode;

fuzz_target!(|data: &[u8]| {
    if let Some(decoded) = base64_decode(data, config::MAX_OSC52_BYTES) {
        assert!(decoded.len() <= config::MAX_OSC52_BYTES);
    }
    // Also exercise the full OSC path at a small limit.
    if let Some(decoded) = base64_decode(data, 16) {
        assert!(decoded.len() <= 16);
    }
});
