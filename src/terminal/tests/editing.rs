use super::super::*;
use super::fill_row;

#[test]
fn wide_glyph_occupies_two_cells() {
    let mut term = Terminal::new(4, 2);
    term.put_char('界');
    let line = term.line(0).expect("line exists");
    assert_eq!(line[0].ch, '界');
    assert!(line[1].wide_dummy);
    assert_eq!(term.cursor(), (2, 0));
}

#[test]
fn full_screen_scroll_keeps_bounded_history() {
    let mut term = Terminal::new(2, 2);
    term.put_char('A');
    term.carriage_return();
    term.linefeed();
    term.put_char('B');
    term.carriage_return();
    term.linefeed();
    term.put_char('C');
    assert_eq!(term.line(0).unwrap()[0].ch, 'B');
    assert_eq!(term.line(1).unwrap()[0].ch, 'C');
    assert_eq!(term.history.front().unwrap().cells[0].ch, 'A');
}

#[test]
fn linefeed_preserves_the_current_column() {
    let mut term = Terminal::new(4, 2);
    term.move_cursor(0, 2);
    term.linefeed();
    assert_eq!(term.cursor(), (2, 1));
}

#[test]
fn scrollback_cell_budget_is_enforced_for_wide_grids() {
    let mut term = Terminal::new(config::MAX_COLS, 2);
    for _ in 0..(config::MAX_SCROLLBACK_CELLS / config::MAX_COLS + 100) {
        term.linefeed();
    }
    assert!(term.history.len() * term.cols() <= config::MAX_SCROLLBACK_CELLS);
}

#[test]
fn private_alternate_screen_does_not_destroy_primary() {
    let mut term = Terminal::new(4, 2);
    term.put_char('P');
    term.set_alternate_screen(true);
    term.put_char('A');
    term.set_alternate_screen(false);
    assert_eq!(term.line(0).unwrap()[0].ch, 'P');
}

#[test]
fn alternate_screen_1049_restores_primary_cursor() {
    let mut term = Terminal::new(8, 3);
    term.move_cursor(2, 5);
    term.set_mode(true, 1049, true);
    term.move_cursor(0, 0);
    term.set_mode(true, 1049, false);
    assert_eq!(term.cursor(), (5, 2));
}

#[test]
fn alternate_screen_47_preserves_its_contents() {
    let mut term = Terminal::new(8, 3);
    term.set_mode(true, 47, true);
    term.put_char('A');
    term.set_mode(true, 47, false);
    term.set_mode(true, 47, true);
    assert_eq!(term.line(0).unwrap()[0].ch, 'A');
}

#[test]
fn alternate_screen_1047_clears_when_reentered() {
    let mut term = Terminal::new(8, 3);
    term.set_mode(true, 1047, true);
    term.put_char('A');
    term.set_mode(true, 1047, false);
    term.set_mode(true, 1047, true);
    assert_eq!(term.line(0).unwrap()[0].ch, ' ');
}

#[test]
fn private_mode_1048_saves_and_restores_the_cursor() {
    let mut term = Terminal::new(8, 3);
    term.move_cursor(2, 5);
    term.set_mode(true, 1048, true);
    term.move_cursor(0, 0);
    term.set_mode(true, 1048, false);
    assert_eq!(term.cursor(), (5, 2));
}

#[test]
fn device_responses_have_a_hard_byte_limit() {
    let mut term = Terminal::new(8, 2);
    for _ in 0..(config::MAX_RESPONSE_BYTES / 4 + 100) {
        term.push_response(b"\x1b[0n");
    }
    let responses = term.take_responses();
    let response_bytes: usize = responses.iter().map(Vec::len).sum();
    assert!(response_bytes <= config::MAX_RESPONSE_BYTES);
}

#[test]
fn truecolor_sgr_is_clamped() {
    let mut term = Terminal::new(4, 2);
    let mut parser = crate::parser::VtParser::new();
    parser.advance(&mut term, b"\x1b[38;2;999;1;2mX");
    assert_eq!(
        term.line(0).unwrap()[0].style.fg,
        Color::Rgb(Rgb::new(255, 1, 2))
    );
}

#[test]
fn default_and_custom_tab_stops_are_honored() {
    let mut term = Terminal::new(20, 2);
    term.tab();
    assert_eq!(term.cursor(), (8, 0));
    term.move_cursor(0, 3);
    term.set_tab_stop();
    term.move_cursor(0, 0);
    term.tab();
    assert_eq!(term.cursor(), (3, 0));
    term.clear_tab_stops(3);
    term.move_cursor(0, 0);
    term.tab();
    assert_eq!(term.cursor(), (19, 0));
}

#[test]
fn back_tab_moves_to_previous_tab_stop() {
    let mut term = Terminal::new(24, 2);
    term.move_cursor(0, 18);
    term.dispatch_csi_with_subparams(&[Some(2)], &[], &[], None, b'Z');
    assert_eq!(term.cursor(), (8, 0));
}

#[test]
fn origin_mode_applies_scroll_region_to_cursor_addressing() {
    let mut term = Terminal::new(10, 5);
    term.set_scroll_region(1, 3);
    term.set_mode(true, 6, true);
    assert_eq!(term.cursor(), (0, 1));
    term.dispatch_csi_with_subparams(&[Some(2), Some(4)], &[], &[], None, b'H');
    assert_eq!(term.cursor(), (3, 2));
    term.dispatch_csi_with_subparams(&[Some(99), Some(1)], &[], &[], None, b'H');
    assert_eq!(term.cursor(), (0, 3));
    term.move_cursor_relative(10, 0);
    assert_eq!(term.cursor(), (0, 3));
    term.set_mode(true, 6, false);
    assert_eq!(term.cursor(), (0, 0));
}

#[test]
fn autowrap_mode_can_be_disabled() {
    let mut term = Terminal::new(3, 2);
    term.set_mode(true, 7, false);
    for ch in ['a', 'b', 'c', 'd'] {
        term.put_char(ch);
    }
    assert_eq!(term.line(0).unwrap()[2].ch, 'd');
    assert_eq!(term.line(1).unwrap()[0].ch, ' ');
    assert_eq!(term.cursor(), (2, 0));
}

#[test]
fn overwriting_half_of_wide_glyph_repairs_the_pair() {
    let mut term = Terminal::new(6, 2);
    term.put_char('界');
    term.carriage_return();
    term.put_char('x');
    let line = term.line(0).unwrap();
    assert_eq!(line[0].ch, 'x');
    assert_eq!(line[1].ch, ' ');
    assert!(!line[1].wide_dummy);
    term.move_cursor(0, 2);
    term.put_char('界');
    term.move_cursor(0, 3);
    term.put_char('y');
    let line = term.line(0).unwrap();
    assert_eq!(line[2].ch, ' ');
    assert_eq!(line[3].ch, 'y');
    assert!(!line[2].wide_dummy);
}

#[test]
fn resize_does_not_leave_half_of_a_wide_glyph() {
    let mut term = Terminal::new(4, 2);
    term.move_cursor(0, 2);
    term.put_char('界');
    term.resize(3, 2);
    let line = term.line(0).unwrap();
    assert!(!line[2].wide_dummy);
    assert_eq!(line[2].ch, ' ');
}

// NEW TEST: backspace with safe indexing does not panic
#[test]
fn backspace_at_column_zero_does_not_panic() {
    let mut term = Terminal::new(4, 2);
    term.move_cursor(0, 0);
    term.backspace();
    assert_eq!(term.cursor(), (0, 0));
}

// NEW TEST: backspace over wide dummy steps back to lead cell
#[test]
fn backspace_over_wide_dummy_steps_to_lead_cell() {
    let mut term = Terminal::new(8, 2);
    term.put_char('界');
    term.put_char('X');
    assert_eq!(term.cursor(), (3, 0));
    term.backspace(); // over 'X'
    assert_eq!(term.cursor(), (2, 0));
    term.backspace(); // over wide dummy -> lead
    assert_eq!(term.cursor(), (0, 0));
}

// NEW TEST: wide char at last column with autowrap does not create orphan
#[test]
fn wide_char_at_last_column_with_autowrap_wraps_to_next_row() {
    let mut term = Terminal::new(4, 2);
    term.move_cursor(0, 3);
    term.put_char('界');
    let first = term.line(0).unwrap();
    assert_eq!(first[3].ch, ' ');
    assert!(!first[3].wide_dummy);
    let second = term.line(1).unwrap();
    assert_eq!(second[0].ch, '界');
    assert!(second[1].wide_dummy);
    assert_eq!(term.cursor(), (2, 1));
}

#[test]
fn wide_char_at_last_column_without_autowrap_writes_replacement() {
    let mut term = Terminal::new(4, 2);
    term.set_mode(true, 7, false);
    term.move_cursor(0, 3);
    term.put_char('界');
    let line = term.line(0).unwrap();
    assert_eq!(line[3].ch, '\u{fffd}');
    assert_eq!(line[3].display_width(), 1);
    assert!(!line[3].wide_dummy);
    assert_eq!(term.line(1).unwrap()[0].ch, ' ');
    assert_eq!(term.cursor(), (3, 0));
}

#[test]
fn erase_does_not_inherit_text_attributes_only_background() {
    let mut term = Terminal::new(8, 2);
    fill_row(&mut term, "abcdefgh");
    // underline + reverse + strike + red background
    term.dispatch_csi_with_subparams(&[Some(4), Some(7), Some(9), Some(41)], &[], &[], None, b'm');
    term.move_cursor(0, 2);
    term.erase_line(0);
    let cell = term.line(0).unwrap()[3];
    assert_eq!(cell.ch, ' ');
    assert_eq!(cell.style.underline, UnderlineStyle::None);
    assert!(!cell.style.reverse);
    assert!(!cell.style.strike);
    assert_eq!(cell.style.bg, Color::Indexed(1));
}

#[test]
fn delete_chars_shifts_left_in_place_and_blanks_the_right_edge() {
    let mut term = Terminal::new(6, 1);
    fill_row(&mut term, "abcdef");
    term.move_cursor(0, 1);
    term.delete_chars(2);
    let text: String = term.line(0).unwrap().iter().map(|c| c.ch).collect();
    assert_eq!(text, "adef  ");
    assert_eq!(term.line(0).unwrap().len(), 6);
}

#[test]
fn delete_and_insert_chars_clamp_huge_counts() {
    let mut term = Terminal::new(5, 1);
    fill_row(&mut term, "abcde");
    term.move_cursor(0, 2);
    term.delete_chars(usize::MAX / 2);
    let text: String = term.line(0).unwrap().iter().map(|c| c.ch).collect();
    assert_eq!(text, "ab   ");
    fill_row(&mut term, "abcde");
    term.move_cursor(0, 1);
    term.insert_chars(usize::MAX / 2);
    let text: String = term.line(0).unwrap().iter().map(|c| c.ch).collect();
    assert_eq!(text, "a    ");
}

#[test]
fn insert_chars_shifts_right_and_drops_overflow() {
    let mut term = Terminal::new(6, 1);
    fill_row(&mut term, "abcdef");
    term.move_cursor(0, 1);
    term.insert_chars(2);
    let text: String = term.line(0).unwrap().iter().map(|c| c.ch).collect();
    assert_eq!(text, "a  bcd");
}

#[test]
fn insert_mode_shifts_text_right_while_typing() {
    let mut term = Terminal::new(6, 1);
    fill_row(&mut term, "abcd");
    term.move_cursor(0, 1);
    term.set_mode(false, 4, true);
    assert!(term.insert_mode());
    term.put_char('X');
    let text: String = term.line(0).unwrap().iter().map(|c| c.ch).collect();
    assert_eq!(text, "aXbcd ");
    term.set_mode(false, 4, false);
    assert!(!term.insert_mode());
    term.put_char('Y');
    let text: String = term.line(0).unwrap().iter().map(|c| c.ch).collect();
    assert_eq!(text, "aXYcd ");
}

#[test]
fn decscnm_reverse_video_mode_toggles_and_resets() {
    let mut term = Terminal::new(8, 2);
    assert!(!term.reverse_video());
    term.set_mode(true, 5, true);
    assert!(term.reverse_video());
    term.set_mode(true, 5, false);
    assert!(!term.reverse_video());
    term.set_mode(true, 5, true);
    term.reset();
    assert!(!term.reverse_video());
    assert!(!term.insert_mode());
}

#[test]
fn custom_word_delimiters_define_word_boundaries() {
    let mut term = Terminal::new(12, 1);
    fill_row(&mut term, "foo-bar baz");
    // With '-' as the only delimiter, "bar" ends at the dash and space.
    assert_eq!(term.word_bounds_at_with((5, 0), "-"), ((4, 0), (6, 0)));
    // With 'o' as a delimiter, clicking it selects the delimiter run.
    assert_eq!(term.word_bounds_at_with((1, 0), "o"), ((1, 0), (2, 0)));
    assert_eq!(term.word_bounds_at_with((0, 0), "o"), ((0, 0), (0, 0)));
    assert_eq!(word_class_with('-', "-"), 3);
    assert_eq!(word_class_with('-', ""), 2);
}

#[test]
fn delete_chars_through_half_a_wide_glyph_leaves_no_orphans() {
    let mut term = Terminal::new(6, 1);
    fill_row(&mut term, "a界bc");
    // Delete the lead cell: the dummy must not survive on its own.
    term.move_cursor(0, 1);
    term.delete_chars(1);
    let line = term.line(0).unwrap();
    assert!(line.iter().all(|c| !c.wide_dummy));
    // Delete only the dummy half: the lead must not survive on its own.
    fill_row(&mut term, "a界bc");
    term.move_cursor(0, 2);
    term.delete_chars(1);
    let line = term.line(0).unwrap();
    assert!(line.iter().all(|c| !c.wide_dummy));
    assert!(line.iter().all(|c| c.display_width() == 1));
}

#[test]
fn erase_chars_edges_repair_wide_pairs() {
    let mut term = Terminal::new(6, 1);
    fill_row(&mut term, "a界bc");
    term.move_cursor(0, 2); // starts on the dummy half
    term.erase_chars(1);
    let line = term.line(0).unwrap();
    assert!(line.iter().all(|c| !c.wide_dummy && c.display_width() == 1));
    fill_row(&mut term, "a界bc");
    term.move_cursor(0, 0);
    term.erase_chars(2); // ends between lead and dummy
    let line = term.line(0).unwrap();
    assert!(line.iter().all(|c| !c.wide_dummy && c.display_width() == 1));
}

#[test]
fn scrolled_in_lines_use_background_only_erase_style() {
    let mut term = Terminal::new(4, 3);
    term.dispatch_csi_with_subparams(&[Some(4), Some(44)], &[], &[], None, b'm');
    term.linefeed();
    term.linefeed();
    term.linefeed();
    let cell = term.line(2).unwrap()[0];
    assert_eq!(cell.style.underline, UnderlineStyle::None);
    assert_eq!(cell.style.bg, Color::Indexed(4));
}
