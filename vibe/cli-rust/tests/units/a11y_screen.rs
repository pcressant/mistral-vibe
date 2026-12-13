//! Accessible mode reads a full-screen surface: new rows once, the chosen option, the edited field.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use vibe_rs::a11y::screen::{update, Field, Marks, Screen};

fn frame(rows: &[&str]) -> Buffer {
    let mut buffer = Buffer::empty(Rect::new(0, 0, 40, rows.len() as u16));
    for (y, row) in rows.iter().enumerate() {
        buffer.set_string(0, y as u16, row, Style::default());
    }
    buffer
}

fn marks(page: &str, selected: Option<&str>) -> Marks {
    Marks {
        page: page.to_owned(),
        selected: selected.map(str::to_owned),
        edit: None,
    }
}

#[test]
fn rows_are_read_once_and_the_choice_on_the_edit_line() {
    let mut screen = Screen::default();
    let buffer = frame(&["Select your theme", "navigate   auto   select"]);
    let first = update(&mut screen, &buffer, marks("Theme", Some("auto")));
    assert_eq!(
        first.lines,
        ["Select your theme", "navigate | auto | select"]
    );
    assert_eq!(first.edit, Some(("Selected: auto".to_owned(), 0)));
    let again = update(&mut screen, &buffer, marks("Theme", Some("auto")));
    assert!(again.lines.is_empty());
}

#[test]
fn a_label_scrolling_into_the_box_is_said_once() {
    let mut screen = Screen::default();
    update(
        &mut screen,
        &frame(&["Pick", "nav   auto   sel"]),
        marks("Theme", Some("auto")),
    );
    let moved = update(
        &mut screen,
        &frame(&["Pick", "nav   dark   sel"]),
        marks("Theme", Some("dark")),
    );
    assert!(moved.lines.is_empty());
    assert_eq!(moved.edit, Some(("Selected: dark".to_owned(), 0)));
}

#[test]
fn a_new_page_is_read_from_its_top() {
    let mut screen = Screen::default();
    let buffer = frame(&["Enter select   Esc back"]);
    update(&mut screen, &buffer, marks("AuthMethod", None));
    let next = update(&mut screen, &buffer, marks("SignInTarget", None));
    assert_eq!(next.lines, ["Enter select | Esc back"]);
}

#[test]
fn the_edited_field_owns_the_edit_line_and_its_row_is_not_read() {
    let mut screen = Screen::default();
    let buffer = frame(&["Paste API key", "•••"]);
    let field = Field {
        row: 1,
        text: "Paste API key: •••".to_owned(),
        column: 18,
    };
    let marks = Marks {
        page: "ApiKey".to_owned(),
        selected: None,
        edit: Some(field),
    };
    let shown = update(&mut screen, &buffer, marks);
    assert_eq!(shown.lines, ["Paste API key"]);
    assert_eq!(shown.edit, Some(("Paste API key: •••".to_owned(), 18)));
}
