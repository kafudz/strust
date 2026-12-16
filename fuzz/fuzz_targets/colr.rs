#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    // First two bytes select the glyph; the rest is treated as font data.
    // Most inputs are rejected by the font parser immediately; valid
    // COLRv1 graphs exercise the painter (any panic fails the run).
    let (glyph_id, font_data) = match data {
        [lo, hi, rest @ ..] => (u16::from_le_bytes([*lo, *hi]), rest),
        _ => return,
    };
    strust::render::fuzz_paint(font_data, glyph_id);
});
