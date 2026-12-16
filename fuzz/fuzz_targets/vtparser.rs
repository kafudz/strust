#![no_main]

use libfuzzer_sys::fuzz_target;
use strust::parser::VtParser;
use strust::terminal::Terminal;

fuzz_target!(|data: &[u8]| {
    let mut term = Terminal::new(80, 24);
    let mut parser = VtParser::new();
    parser.advance(&mut term, data);
    // Invariants the renderer relies on. Hard assert (not debug_assert):
    // a violation must fail the fuzz run in any build profile.
    let (col, row) = term.cursor();
    assert!(col < term.cols() && row < term.rows());
});
