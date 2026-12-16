#![no_main]

use libfuzzer_sys::fuzz_target;
use strust::config;
use strust::terminal::decode_sixel;

fuzz_target!(|data: &[u8]| {
    if let Some(image) = decode_sixel(data) {
        assert!(image.width <= config::MAX_SIXEL_DIMENSION);
        assert!(image.height <= config::MAX_SIXEL_DIMENSION);
        assert_eq!(image.pixels.len(), image.width * image.height);
        assert!(image.pixels.len() <= config::MAX_SIXEL_PIXELS);
    }
});
