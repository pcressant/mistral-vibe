//! Accessible mode reads a frame as text rows, columns and the selected row.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use vibe_rs::a11y::scrape::{clean, rows};
use vibe_rs::ui::list_cursor;

#[test]
fn clean_drops_drawing_glyphs_and_splits_wide_gaps() {
    assert_eq!(
        clean("│ ⠋ Generating…   ⌕ search │"),
        "Generating… | ⌕ search"
    );
    assert_eq!(clean("  ▶  Allow   once "), "Allow | once");
}

#[test]
fn clean_names_the_current_value() {
    assert_eq!(clean("\u{203A} High"), "High (current)");
    assert_eq!(clean("\u{203A}"), "\u{203A}");
}

#[test]
fn rows_split_columns_and_find_the_cursor_bar() {
    let mut buffer = Buffer::empty(Rect::new(0, 0, 30, 3));
    buffer.set_string(0, 0, "│ name      value │", Style::default());
    buffer.set_string(2, 1, "Low", Style::default());
    buffer.set_string(2, 2, "High", Style::default().bg(list_cursor::bar_color()));
    let found = rows(&buffer, buffer.area);
    assert_eq!(found.len(), 3);
    assert_eq!(found[0].segments, ["name", "value"]);
    assert_eq!(found[1].selected, None);
    assert_eq!(found[2].selected.as_deref(), Some("High"));
}

#[test]
fn a_reversed_label_is_a_selection_but_a_caret_is_not() {
    let reversed = Style::default().add_modifier(Modifier::REVERSED);
    let mut buffer = Buffer::empty(Rect::new(0, 0, 20, 2));
    buffer.set_string(0, 0, "/model", reversed);
    buffer.set_string(0, 1, "abc", Style::default());
    buffer.set_string(3, 1, " ", reversed);
    let found = rows(&buffer, buffer.area);
    assert_eq!(found[0].selected.as_deref(), Some("/model"));
    assert_eq!(found[1].selected, None);
}

#[test]
fn a_linked_cell_reads_as_its_label() {
    let mut buffer = Buffer::empty(Rect::new(0, 0, 10, 1));
    buffer.set_string(0, 0, "go x", Style::default());
    buffer[(3, 0)].set_symbol("\x1b]8;;https://example.com\x07x\x1b]8;;\x07");
    assert_eq!(rows(&buffer, buffer.area)[0].segments, ["go x"]);
}

#[test]
fn one_cell_in_the_selection_color_is_a_caret() {
    let bar = Style::default().bg(list_cursor::bar_color());
    let mut buffer = Buffer::empty(Rect::new(0, 0, 20, 1));
    buffer.set_string(0, 0, "/  Search", Style::default());
    buffer.set_string(3, 0, "S", bar);
    assert_eq!(rows(&buffer, buffer.area)[0].selected, None);
}

#[test]
fn a_wide_character_is_read_once_without_the_blank_it_covers() {
    let mut buffer = Buffer::empty(Rect::new(0, 0, 12, 1));
    buffer.set_string(0, 0, "中文 ok", Style::default());
    assert_eq!(
        vibe_rs::a11y::scrape::span(&buffer, 0, 0, 12).trim_end(),
        "中文 ok"
    );
    assert_eq!(rows(&buffer, buffer.area)[0].segments, vec!["中文 ok"]);
}
