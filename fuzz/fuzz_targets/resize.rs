#![no_main]

use libfuzzer_sys::fuzz_target;
use strust::parser::VtParser;
use strust::terminal::Terminal;

fuzz_target!(|data: &[u8]| {
    if data.len() < 2 {
        return;
    }
    let mut cols = 2 + usize::from(data[0]) % 200;
    let mut rows = 2 + usize::from(data[1]) % 60;
    let mut term = Terminal::new(cols, rows);
    let mut parser = VtParser::new();
    // Feed in chunks, resizing (reflow!) between them; derive each new
    // geometry from the chunk's first bytes so sequences explore it.
    let mut rest = &data[2..];
    let mut round = 0usize;
    while !rest.is_empty() {
        let take = (round * 37 % 251 + 1).min(rest.len());
        let (head, tail) = rest.split_at(take);
        parser.advance(&mut term, head);
        cols = 2 + (head.first().copied().unwrap_or(0) as usize + round) % 200;
        rows = 2 + (head.get(1).copied().unwrap_or(0) as usize + round) % 60;
        term.resize(cols, rows);
        let (col, row) = term.cursor();
        assert!(col < term.cols() && row < term.rows());
        for r in 0..term.rows() {
            if let Some(line) = term.line(r) {
                assert_eq!(line.len(), term.cols());
            }
        }
        rest = tail;
        round += 1;
    }
});
