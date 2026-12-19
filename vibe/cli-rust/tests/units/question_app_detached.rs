//! Accessible mode: the free-text answer is edited on a dedicated row below
//! the choices — typing opens it directly (no Enter first), Enter validates,
//! Esc leaves it keeping the text. Outside accessible mode, typing stays inline.

use crossterm::event::KeyCode;
use vibe_rs::app::App;
use vibe_rs::question_app::other_option_idx;
use vibe_rs::question_input::{handle_key, handle_paste};

use crate::support::{key, press_question as press, question, stub, with_question, with_questions};

fn focused_other(mut app: App) -> App {
    app.a11y.enable();
    app.question_app
        .list
        .select(other_option_idx(&app).unwrap());
    app
}

fn send(app: &mut App, code: KeyCode) {
    handle_key(app, &stub(), key(code));
}

fn other(app: &App) -> &str {
    app.question_app
        .other_texts
        .get(&0)
        .map_or("", String::as_str)
}

#[test]
fn enter_on_the_other_row_opens_the_detached_field() {
    let mut app = focused_other(with_question(false));

    send(&mut app, KeyCode::Enter);

    assert!(app.question_app.other_detached);
}

#[test]
fn typing_opens_the_field_without_enter_first() {
    let mut app = focused_other(with_question(false));

    press(&mut app, KeyCode::Char('o'));
    press(&mut app, KeyCode::Char('u'));
    press(&mut app, KeyCode::Char('i'));

    assert!(app.question_app.other_detached);
    assert_eq!(other(&app), "oui");
}

#[test]
fn paste_opens_the_field_and_inserts_the_text() {
    let mut app = focused_other(with_question(false));

    handle_paste(&mut app, "collé".to_string());

    assert!(app.question_app.other_detached);
    assert_eq!(other(&app), "collé");
}

#[test]
fn typing_edits_the_answer_once_the_field_is_open() {
    let mut app = focused_other(with_question(false));
    send(&mut app, KeyCode::Enter);

    press(&mut app, KeyCode::Char('o'));
    press(&mut app, KeyCode::Char('u'));
    press(&mut app, KeyCode::Char('i'));

    assert_eq!(other(&app), "oui");
}

#[test]
fn esc_leaves_the_field_keeping_the_typed_text() {
    let mut app = focused_other(with_question(false));
    send(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Char('o'));

    send(&mut app, KeyCode::Esc);

    assert!(!app.question_app.other_detached);
    assert_eq!(other(&app), "o");
}

#[test]
fn enter_in_the_field_validates_and_returns_to_the_choices() {
    let mut app = with_questions(vec![
        question("Un", &["A"], false),
        question("Deux", &["B"], false),
    ]);
    app.a11y.enable();
    app.question_app
        .list
        .select(other_option_idx(&app).unwrap());
    send(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Char('o'));
    press(&mut app, KeyCode::Char('u'));
    press(&mut app, KeyCode::Char('i'));

    send(&mut app, KeyCode::Enter);

    assert!(!app.question_app.other_detached);
    assert!(app.question_app.answers.contains_key(&0));
    assert_eq!(app.question_app.current_question_idx, 1);
}

#[test]
fn leaving_the_other_row_closes_the_detached_field() {
    let mut app = focused_other(with_question(false));
    send(&mut app, KeyCode::Enter);
    app.question_app.list.select(0);

    send(&mut app, KeyCode::Char('x'));

    assert!(!app.question_app.other_detached);
}

#[test]
fn without_accessible_mode_typing_stays_inline() {
    let mut app = with_question(false);
    app.question_app
        .list
        .select(other_option_idx(&app).unwrap());

    press(&mut app, KeyCode::Char('a'));

    assert!(!app.question_app.other_detached);
    assert_eq!(other(&app), "a");
}
