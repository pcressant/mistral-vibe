//! Accessible mode parks the terminal cursor on the free-text caret, as its edit line.

use ratatui::layout::Position;
use ratatui::style::Modifier;
use vibe_rs::app::App;
use vibe_rs::question_app::other_option_idx;

use crate::support::{question, render, row, with_questions};

const WIDTH: u16 = 60;
const HEIGHT: u16 = 20;

fn app_with_answer(answer: &str, cursor: usize) -> App {
    let mut app = with_questions(vec![question("Choose", &["First"], false)]);
    app.a11y.enable();
    app.view.cursor_on = true;
    let other = other_option_idx(&app).unwrap();
    app.question_app.list.select(other);
    app.question_app.other_texts.insert(0, answer.into());
    app.question_app.other_cursor = cursor;
    app
}

fn draw(app: &mut App) -> ratatui::buffer::Buffer {
    render(WIDTH, HEIGHT, |f| {
        vibe_rs::ui::question_app::draw(app, f, f.area())
    })
}

/// The painted caret cell: the one cell drawn reversed on the answer's row.
fn painted_caret(buffer: &ratatui::buffer::Buffer, needle: &str) -> Position {
    let y = (0..HEIGHT)
        .find(|&y| row(buffer, y).contains(needle))
        .unwrap_or_else(|| panic!("no row shows {needle:?}"));
    (0..WIDTH)
        .map(|x| Position::new(x, y))
        .find(|at| buffer[(at.x, at.y)].modifier.contains(Modifier::REVERSED))
        .unwrap_or_else(|| panic!("no caret painted on the row showing {needle:?}"))
}

#[test]
fn the_cursor_parks_on_the_painted_caret() {
    let mut app = app_with_answer("hello", 2);
    let buffer = draw(&mut app);

    assert_eq!(
        app.view.cursor_position,
        Some(painted_caret(&buffer, "hello"))
    );
}

#[test]
fn the_field_region_starts_right_of_the_option_prefix() {
    let mut app = app_with_answer("hello", 5);
    draw(&mut app);

    let field = app.view.a11y_regions.field.expect("field region");
    let other = app.question_app.other_field.expect("other field");
    assert_eq!(field.x, other.x);
    assert_eq!(field.width, other.text_width - 1);
    let caret = app.view.cursor_position.expect("caret");
    assert_eq!(caret.x, other.x + 5);
}

#[test]
fn an_empty_field_parks_the_cursor_on_the_placeholder() {
    let mut app = app_with_answer("", 0);
    let buffer = draw(&mut app);

    assert_eq!(
        app.view.cursor_position,
        Some(painted_caret(&buffer, "Type your answer"))
    );
    assert!(app.view.a11y_regions.field.is_some());
}

#[test]
fn a_wrapped_answer_parks_the_cursor_on_its_own_row() {
    let answer = "alpha beta gamma delta epsilon zeta eta theta iota kappa lambda mu nu";
    let mut app = app_with_answer(answer, answer.len());
    let buffer = draw(&mut app);

    let caret = app.view.cursor_position.expect("caret");
    let first = (0..HEIGHT)
        .find(|&y| row(&buffer, y).contains("alpha beta"))
        .expect("first row");
    assert_eq!(caret.y, first + 1);
    assert_eq!(caret, painted_caret(&buffer, "kappa lambda"));
}

#[test]
fn an_unfocused_row_publishes_no_caret() {
    let mut app = app_with_answer("hello", 2);
    app.question_app.list.select(0);
    draw(&mut app);

    assert_eq!(app.view.cursor_position, None);
    assert_eq!(app.view.a11y_regions.field, None);
}

#[test]
fn accessible_mode_off_publishes_no_caret() {
    let mut app = app_with_answer("hello", 2);
    app.a11y = Default::default();
    draw(&mut app);

    assert_eq!(app.view.cursor_position, None);
    assert_eq!(app.view.a11y_regions.field, None);
}

#[test]
fn a_locked_answer_publishes_no_caret() {
    let mut app = app_with_answer("hello", 5);
    app.question_app.answers.insert(0, ("hello".into(), true));
    draw(&mut app);

    assert_eq!(app.view.cursor_position, None);
    assert_eq!(app.view.a11y_regions.field, None);
}
