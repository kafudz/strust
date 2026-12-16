use super::super::*;
use crate::parser::VtParser;

#[test]
fn resize_reflows_wrapped_lines_when_growing() {
    let mut term = Terminal::new(5, 4);
    for ch in "abcdefghij".chars() {
        term.put_char(ch);
    }
    assert_eq!(term.line(0).unwrap()[0].ch, 'a');
    assert_eq!(term.line(1).unwrap()[0].ch, 'f');
    term.resize(10, 4);
    let line0: String = term.line(0).unwrap().iter().map(|c| c.ch).collect();
    assert_eq!(line0, "abcdefghij");
    assert_eq!(term.line(1).unwrap()[0].ch, ' ');
    // Cursor was past the end on the wrapped second line; it lands after j.
    assert_eq!(term.cursor(), (9, 0));
}

#[test]
fn resize_reflows_wrapped_lines_when_shrinking() {
    let mut term = Terminal::new(10, 4);
    for ch in "abcdefghij".chars() {
        term.put_char(ch);
    }
    term.resize(5, 4);
    let line0: String = term.line(0).unwrap().iter().map(|c| c.ch).collect();
    let line1: String = term.line(1).unwrap().iter().map(|c| c.ch).collect();
    assert_eq!(line0, "abcde");
    assert_eq!(line1, "fghij");
    assert_eq!(term.cursor(), (4, 1));
}

#[test]
fn resize_reflow_keeps_unwrapped_lines_intact() {
    let mut term = Terminal::new(6, 3);
    for ch in "abc".chars() {
        term.put_char(ch);
    }
    term.carriage_return();
    term.linefeed();
    for ch in "xyzw".chars() {
        term.put_char(ch);
    }
    term.resize(4, 3);
    let line0: String = term.line(0).unwrap().iter().map(|c| c.ch).collect();
    let line1: String = term.line(1).unwrap().iter().map(|c| c.ch).collect();
    assert_eq!(line0, "abc ");
    assert_eq!(line1, "xyzw");
}

#[test]
fn reflow_does_not_glue_lines_after_clear_and_home() {
    // Regression: output wraps, then ESC[2J ESC[H + fresh text. The stale
    // wrap flag on the first row used to glue "hi" and "yo" into one line
    // on resize.
    let mut term = Terminal::new(5, 4);
    let mut parser = VtParser::new();
    parser.advance(&mut term, b"abcdefghij");
    parser.advance(&mut term, b"\x1b[2J\x1b[Hhi\r\nyo");
    term.resize(10, 4);
    let line0: String = term.line(0).unwrap().iter().map(|c| c.ch).collect();
    let line1: String = term.line(1).unwrap().iter().map(|c| c.ch).collect();
    assert_eq!(line0.trim_end(), "hi");
    assert_eq!(line1.trim_end(), "yo");
}

#[test]
fn reflow_does_not_glue_erased_row_to_old_continuation() {
    // Regression: erase a wrapped row (ESC[2K) and write new text; resize
    // must not merge it with the old continuation row.
    let mut term = Terminal::new(5, 4);
    let mut parser = VtParser::new();
    parser.advance(&mut term, b"abcdefghij\x1b[H\x1b[2Kok");
    term.resize(10, 4);
    let line0: String = term.line(0).unwrap().iter().map(|c| c.ch).collect();
    let line1: String = term.line(1).unwrap().iter().map(|c| c.ch).collect();
    assert_eq!(line0.trim_end(), "ok");
    assert_eq!(line1.trim_end(), "fghij");
}

#[test]
fn resize_roundtrip_is_lossless_for_wrapped_and_plain_lines() {
    let mut term = Terminal::new(10, 12);
    let mut parser = VtParser::new();
    parser.advance(&mut term, b"short\r\naverylongwordthatwrapsaround\r\nmid");
    let before: Vec<String> = (0..12)
        .map(|row| {
            term.line(row)
                .unwrap()
                .iter()
                .map(|c| c.ch)
                .collect::<String>()
                .trim_end()
                .to_owned()
        })
        .collect();
    term.resize(6, 12);
    term.resize(10, 12);
    let after: Vec<String> = (0..12)
        .map(|row| {
            term.line(row)
                .unwrap()
                .iter()
                .map(|c| c.ch)
                .collect::<String>()
                .trim_end()
                .to_owned()
        })
        .collect();
    assert_eq!(before, after);
}

#[test]
fn resize_preserves_colored_trailing_spaces() {
    // Trailing blanks with a background color are content, not padding:
    // reflow must not trim them away.
    let mut term = Terminal::new(8, 2);
    let mut parser = VtParser::new();
    parser.advance(&mut term, b"\x1b[41mab  \x1b[0m");
    term.resize(12, 2);
    let line = term.line(0).unwrap();
    assert_eq!(line[2].ch, ' ');
    assert_eq!(line[2].style.bg, Color::Indexed(1));
    assert_eq!(line[3].style.bg, Color::Indexed(1));
    assert_eq!(term.line(0).unwrap()[4].style.bg, Color::DefaultBg);
}

#[test]
fn resize_keeps_wrap_pending_cursor_past_the_last_char() {
    let mut term = Terminal::new(5, 3);
    for ch in "abcde".chars() {
        term.put_char(ch);
    }
    // Cursor is wrap-pending after 'e'; after growing it must sit past
    // 'e', not on it, so the next char appends instead of overwriting.
    term.resize(10, 3);
    assert_eq!(term.cursor(), (5, 0));
    term.put_char('f');
    let line0: String = term.line(0).unwrap().iter().map(|c| c.ch).collect();
    assert_eq!(line0.trim_end(), "abcdef");
}

#[test]
fn resize_overflow_lines_go_to_scrollback() {
    let mut term = Terminal::new(10, 3);
    let mut parser = VtParser::new();
    parser.advance(&mut term, b"first\r\nsecond\r\nthird");
    // Shrink height: reflow keeps the bottom lines on screen and pushes
    // the drained top line into history instead of losing it.
    term.resize(10, 2);
    assert!(term.scroll_view(1));
    // display_line (not line) accounts for the scrollback view offset.
    let top: String = term.display_line(0).unwrap().iter().map(|c| c.ch).collect();
    assert_eq!(top.trim_end(), "first");
}

#[test]
fn reflow_does_not_glue_after_linefeed_onto_wrapped_row() {
    // Wrapped segments on rows 0..2; LF back onto row 1 and overwrite:
    // row 1 must no longer be glued to row 2 after resize.
    let mut term = Terminal::new(5, 4);
    let mut parser = VtParser::new();
    parser.advance(&mut term, b"abcdefghijklmno\x1b[H\r\nX");
    term.resize(15, 4);
    let line0: String = term.line(0).unwrap().iter().map(|c| c.ch).collect();
    let line1: String = term.line(1).unwrap().iter().map(|c| c.ch).collect();
    let line2: String = term.line(2).unwrap().iter().map(|c| c.ch).collect();
    assert_eq!(line0.trim_end(), "abcde");
    assert_eq!(line1.trim_end(), "Xghij");
    assert_eq!(line2.trim_end(), "klmno");
}

#[test]
fn reflow_does_not_glue_after_cursor_restore() {
    let mut term = Terminal::new(5, 4);
    let mut parser = VtParser::new();
    // Wrap across rows 0..2, park the saved cursor on row 1, overwrite at
    // home, then restore: row 1 must not stay glued to row 2.
    parser.advance(&mut term, b"abcdefghijklmno\x1b[2;3H\x1b[s\x1b[HZZ\x1b[uQ");
    term.resize(15, 4);
    let line1: String = term.line(1).unwrap().iter().map(|c| c.ch).collect();
    let line2: String = term.line(2).unwrap().iter().map(|c| c.ch).collect();
    assert!(!line1.contains("klmno"), "row1 glued to row2: {line1:?}");
    assert_eq!(line2.trim_end(), "klmno");
}

#[test]
fn resize_reflows_scrollback_lines() {
    let mut term = Terminal::new(10, 3);
    let mut parser = VtParser::new();
    // 30-char wrapped line scrolls its first segment into history, then a
    // fresh line at the bottom.
    parser.advance(&mut term, b"0123456789ABCDEFGHIJklmnopqrst\r\nend");
    term.resize(6, 3);
    // Screen reflow also drains two segments into history, so scroll all
    // the way up (4 history lines after reflow) to the first segment.
    assert!(term.scroll_view(4));
    let top: String = term.display_line(0).unwrap().iter().map(|c| c.ch).collect();
    let second: String = term.display_line(1).unwrap().iter().map(|c| c.ch).collect();
    assert_eq!(top.trim_end(), "012345");
    assert_eq!(second.trim_end(), "6789AB");
}

#[test]
fn resize_overflow_lines_rejoin_in_scrollback_when_growing_back() {
    let mut term = Terminal::new(10, 3);
    let mut parser = VtParser::new();
    parser.advance(&mut term, b"0123456789ABCDEFGHIJ\r\nend");
    // Shrink cols+rows: the 20-char logical line rewraps to 4 segments,
    // 5 lines total in a 2-row screen -> top segments drain to history.
    term.resize(5, 2);
    // Grow back: drained segments rejoin into the original logical line
    // and are pulled back onto the screen (combined history+screen
    // reflow), rather than staying split in scrollback.
    term.resize(10, 3);
    let line0: String = term.line(0).unwrap().iter().map(|c| c.ch).collect();
    let line1: String = term.line(1).unwrap().iter().map(|c| c.ch).collect();
    let line2: String = term.line(2).unwrap().iter().map(|c| c.ch).collect();
    assert_eq!(line0.trim_end(), "0123456789");
    assert_eq!(line1.trim_end(), "ABCDEFGHIJ");
    assert_eq!(line2.trim_end(), "end");
    assert!(!term.scroll_view(1), "no history left after pull-back");
}

#[test]
fn resize_overflow_lines_survive_while_alternate_screen_active() {
    let mut term = Terminal::new(10, 3);
    let mut parser = VtParser::new();
    parser.advance(&mut term, b"first\r\nsecond\r\nthird");
    // Enter alternate screen, then shrink: primary-screen overflow must
    // still land in scrollback, not be discarded.
    term.set_mode(true, 47, true);
    term.resize(10, 2);
    term.set_mode(true, 47, false);
    assert!(term.scroll_view(1));
    let top: String = term.display_line(0).unwrap().iter().map(|c| c.ch).collect();
    assert_eq!(top.trim_end(), "first");
}

#[test]
fn resize_remaps_cursor_after_wide_characters() {
    // Cursor offset within a logical line must be counted in the same
    // units the rewrap pass uses (non-dummy cells), or it lands wrong
    // (or at the origin) whenever wide characters precede it.
    let mut term = Terminal::new(6, 3);
    for ch in ['a', 'b', '\u{754c}', 'c'] {
        term.put_char(ch);
    }
    assert_eq!(term.cursor(), (5, 0));
    term.resize(10, 3);
    assert_eq!(term.cursor(), (5, 0));
    term.put_char('d');
    // Cells: a b <wide lead> <dummy> c d — 'd' must land right after 'c'
    // (col 5), not overwrite it or jump past a wide char.
    let line = term.line(0).unwrap();
    assert_eq!(line[4].ch, 'c');
    assert_eq!(line[5].ch, 'd');
}

#[test]
fn reflow_does_not_glue_when_jumping_into_a_continuation_row() {
    // Overwriting a continuation row via an absolute cursor jump must
    // break the join from the row above as well as the join below it.
    let mut term = Terminal::new(5, 4);
    let mut parser = VtParser::new();
    parser.advance(&mut term, b"abcdefghijklmno\x1b[2;1HZZZZZ");
    term.resize(15, 4);
    let line0: String = term.line(0).unwrap().iter().map(|c| c.ch).collect();
    let line1: String = term.line(1).unwrap().iter().map(|c| c.ch).collect();
    let line2: String = term.line(2).unwrap().iter().map(|c| c.ch).collect();
    assert_eq!(line0.trim_end(), "abcde");
    assert_eq!(line1.trim_end(), "ZZZZZ");
    assert_eq!(line2.trim_end(), "klmno");
}

#[test]
fn resize_roundtrip_over_multiple_widths_is_lossless() {
    // Property: for any width sequence that returns to the starting
    // geometry, the visible content and the combined scrollback+screen
    // logical lines are identical to the original.
    let mut term = Terminal::new(20, 12);
    let mut parser = VtParser::new();
    let mut input: Vec<u8> = Vec::new();
    for line in [
        "alpha beta gamma delta epsilon",
        "x",
        "ab\u{754c}cd\u{754c}efghij",
    ] {
        input.extend_from_slice(line.as_bytes());
        input.extend_from_slice(b"\r\n");
    }
    input.extend_from_slice(b"\x1b[41mred bg spaces   \x1b[0m\r\nlast line here");
    parser.advance(&mut term, &input);
    let snapshot = |term: &Terminal| -> Vec<String> {
        (0..12)
            .map(|row| {
                term.line(row)
                    .unwrap()
                    .iter()
                    .map(|c| c.ch)
                    .collect::<String>()
                    .trim_end()
                    .to_owned()
            })
            .collect()
    };
    let combined_text = |term: &Terminal| -> Vec<String> {
        // Join wrapped segments (by flag) into logical lines: physical row
        // breaks legitimately move with width, logical content must not.
        let mut logical: Vec<String> = Vec::new();
        let mut current = String::new();
        for entry in term.history.iter() {
            current.extend(entry.cells.iter().map(|c| c.ch));
            if !entry.wrapped {
                logical.push(std::mem::take(&mut current));
            }
        }
        for (i, line) in term.primary.lines.iter().enumerate() {
            current.extend(line.iter().map(|c| c.ch));
            if !term.primary.wrapped.get(i).copied().unwrap_or(false) {
                logical.push(std::mem::take(&mut current));
            }
        }
        if !current.is_empty() {
            logical.push(current);
        }
        let mut logical: Vec<String> = logical.iter().map(|l| l.trim_end().to_owned()).collect();
        while logical.last().is_some_and(|l| l.is_empty()) {
            logical.pop();
        }
        logical
    };
    let before_screen = snapshot(&term);
    let before_combined = combined_text(&term);
    // Intermediate widths may carry wide-char padding blanks at segment
    // ends (grid artifacts, dropped on the next reflow); the invariant
    // that matters is lossless return to the starting geometry.
    for cols in [7, 13, 5, 20] {
        term.resize(cols, 12);
    }
    assert_eq!(combined_text(&term), before_combined);
    assert_eq!(snapshot(&term), before_screen);
}

#[test]
#[ignore = "resize throughput benchmark; run with --ignored --nocapture"]
fn resize_throughput_smoke() {
    use std::time::Instant;
    // Full scrollback at 200 cols: reflow cost regression guard.
    let mut term = Terminal::new(200, 50);
    let mut parser = VtParser::new();
    for i in 0..9000 {
        parser.advance(
            &mut term,
            format!("line {i} some text to wrap around the two-hundred column width boundary check padding padding\n").as_bytes(),
        );
    }
    // History is cell-capped (1M cells / 200 cols = 5000 lines).
    assert!(term.history.len() > 4000, "history={}", term.history.len());
    let start = Instant::now();
    for cols in [120, 200, 80, 200] {
        term.resize(cols, 50);
    }
    let elapsed = start.elapsed();
    eprintln!("resize reflow: 4 resizes over ~9k scrollback lines in {elapsed:?}");
    assert!(
        elapsed < std::time::Duration::from_secs(10),
        "resize reflow regression: {elapsed:?}"
    );
}

#[test]
fn resize_keeps_cursor_on_blank_row_after_trailing_newline() {
    // Regression: cursor sits on a blank row below the text. Multi-width
    // resize 20 -> 7 -> 33 -> 20 must not drop that row and clamp the
    // cursor onto the last text row; typing must land on the blank row.
    let mut term = Terminal::new(20, 3);
    let mut parser = VtParser::new();
    parser.advance(&mut term, b"aaaaaaaaaa\r\nbbbbbbbbbb\n");
    assert_eq!(term.cursor(), (10, 2));
    for cols in [7, 33, 20] {
        term.resize(cols, 3);
    }
    assert_eq!(term.cursor(), (0, 2));
    term.put_char('X');
    let row0: String = term.line(0).unwrap().iter().map(|c| c.ch).collect();
    let row1: String = term.line(1).unwrap().iter().map(|c| c.ch).collect();
    let row2: String = term.line(2).unwrap().iter().map(|c| c.ch).collect();
    assert_eq!(row0, "aaaaaaaaaa          ");
    assert_eq!(row1, "bbbbbbbbbb          ");
    assert_eq!(row2, "X                   ");
}

#[test]
fn resize_keeps_cursor_row_when_content_exceeds_screen() {
    // Shrink so reflowed content is taller than the screen while the
    // cursor is on a blank row below the text: older rows scroll to
    // history, the cursor row stays visible, no overwrite.
    let mut term = Terminal::new(20, 3);
    let mut parser = VtParser::new();
    parser.advance(&mut term, b"aaaaaaaaaa\r\nbbbbbbbbbb\n");
    term.resize(7, 3);
    assert_eq!(term.cursor(), (0, 2));
    term.put_char('X');
    let row2: String = term.line(2).unwrap().iter().map(|c| c.ch).collect();
    assert_eq!(row2, "X      ");
    for r in 0..term.rows() {
        let txt: String = term.line(r).unwrap().iter().map(|c| c.ch).collect();
        assert!(!txt.contains('X') || r == 2, "X on text row {r}: {txt:?}");
    }
}

/// Tiny deterministic PRNG (xorshift64*) so the property test needs no
/// extra dependency and is reproducible.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

/// Deterministic property test: for many pseudo-random contents and
/// resize sequences, the logical text content (rows joined by unwrapped
/// continuation, trimmed, blanks dropped) must be invariant under
/// resize away-and-back, and the cursor must stay on a blank or
/// end-of-line position - never onto existing text.
#[test]
fn resize_roundtrip_property_random_contents() {
    let alphabet = b"abcd efgh\txyz";
    for seed in [1u64, 7, 42, 0x5EED, 0xDEAD_BEEF] {
        let mut rng = Rng(seed ^ 0x9E37_79B9_7F4A_7C15);
        for case in 0..60 {
            let cols0 = 4 + rng.below(28);
            let rows0 = 3 + rng.below(6);
            let mut term = Terminal::new(cols0, rows0);
            let mut parser = VtParser::new();
            let nbytes = 20 + rng.below(180);
            let mut data: Vec<u8> = Vec::with_capacity(nbytes);
            for i in 0..nbytes {
                if i > 0 && rng.below(9) == 0 {
                    data.extend_from_slice(b"\r\n");
                } else {
                    data.push(alphabet[rng.below(alphabet.len())]);
                }
            }
            // No tabs expansion surprises: parser handles \t; content
            // comparison below uses the screen, so tabs are fine either way.
            parser.advance(&mut term, &data);
            let snapshot = |t: &Terminal| -> Vec<String> {
                // Logical lines over the combined history+screen buffer:
                // rows joined when the row below is a continuation
                // (wrapped flag), trailing blanks trimmed, empty
                // logical lines dropped.
                let mut out: Vec<String> = Vec::new();
                let mut cur = String::new();
                let mut combined: Vec<(&[Cell], bool)> = Vec::new();
                for h in t.history.iter() {
                    combined.push((h.cells.as_slice(), h.wrapped));
                }
                for (line, flag) in t
                    .screen()
                    .lines
                    .iter()
                    .zip(t.screen().wrapped.iter().copied())
                {
                    combined.push((line.as_slice(), flag));
                }
                let last = combined.len().saturating_sub(1);
                for (i, (line, wrapped)) in combined.iter().enumerate() {
                    let text: String = line.iter().map(|c| c.ch).collect();
                    cur.push_str(text.trim_end());
                    if i == last || !wrapped {
                        out.push(std::mem::take(&mut cur));
                    }
                }
                out.retain(|l| !l.is_empty());
                out
            };
            let before = snapshot(&term);
            let cursor_before = term.cursor();
            let cols1 = 4 + rng.below(28);
            term.resize(cols1, rows0);
            // Cursor column bounded, row within screen.
            let (cc, cr) = term.cursor();
            assert!(
                cc < cols1,
                "seed={seed} case={case}: cursor col {cc} >= {cols1}"
            );
            assert!(
                cr < rows0,
                "seed={seed} case={case}: cursor row {cr} >= {rows0}"
            );
            term.resize(cols0, rows0);
            let after = snapshot(&term);
            assert_eq!(
                before, after,
                "seed={seed} case={case} cols {cols0}->{cols1}->{cols0} data={data:?} cursor_before={cursor_before:?}"
            );
            // Typing must never overwrite existing text. The cursor
            // cell may legitimately be the last cell of a full line
            // (wrap-pending past the end) or column 0 of a continuation
            // row; it must never sit strictly inside existing text -
            // i.e. have a non-blank cell to its right on the same row,
            // or be a text cell with another text cell after it.
            let (pc, pr) = term.cursor();
            let row_cells = term.line(pr).unwrap();
            let cursor_cell = row_cells[pc].ch;
            let has_text_after = row_cells[pc + 1..].iter().any(|c| c.ch != ' ');
            assert!(
                cursor_cell == ' ' || !has_text_after,
                "seed={seed} case={case}: cursor inside text {cursor_cell:?} at ({pc},{pr}) has_text_after={has_text_after} data={data:?} cols {cols0}->{cols1}->{cols0} cursor_before={cursor_before:?}"
            );
            term.put_char('\u{2403}'); // ☐ probe (display width 1)
        }
    }
}
