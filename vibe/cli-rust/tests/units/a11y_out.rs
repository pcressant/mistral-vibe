//! The edit line is always fully rewritten, never patched incrementally.
//!
//! Screen readers (NVDA on Windows in particular) only re-read a terminal
//! line when its content is rewritten: cursor-move-only or append-only
//! updates leave their model stale (one character on the braille display,
//! selection not tracked). These tests pin the full-rewrite behavior that
//! `Out::render` must keep, mirroring what PSReadLine does.

use vibe_rs::a11y::out::Out;

fn render(out: &mut Out, text: &str, column: usize) -> String {
    out.render(&[], Some((text.to_owned(), column)), false, 80)
}

#[test]
fn first_frame_shows_the_cursor_and_draws_the_edit_line() {
    let mut out = Out::default();
    assert_eq!(render(&mut out, "", 0), "\x1b[?25h\r\x1b[2K\r");
}

#[test]
fn typing_rewrites_the_full_line_on_every_keystroke() {
    let mut out = Out::default();
    render(&mut out, "", 0);

    assert_eq!(render(&mut out, "S", 1), "\r\x1b[2KS\r\x1b[1C");
    assert_eq!(render(&mut out, "SQL", 3), "\r\x1b[2KSQL\r\x1b[3C");
    assert_eq!(render(&mut out, "SQLite", 6), "\r\x1b[2KSQLite\r\x1b[6C");
}

#[test]
fn caret_movement_rewrites_the_full_line() {
    let mut out = Out::default();
    render(&mut out, "hello", 5);

    assert_eq!(render(&mut out, "hello", 2), "\r\x1b[2Khello\r\x1b[2C");
    assert_eq!(render(&mut out, "hello", 4), "\r\x1b[2Khello\r\x1b[4C");
}

#[test]
fn complex_edits_keep_the_full_rewrite() {
    let mut out = Out::default();
    render(&mut out, "hello", 5);

    assert_eq!(render(&mut out, "help", 2), "\r\x1b[2Khelp\r\x1b[2C");
}

#[test]
fn insertion_in_the_middle_keeps_the_full_rewrite() {
    let mut out = Out::default();
    render(&mut out, "hello", 5);

    assert_eq!(render(&mut out, "hello!", 3), "\r\x1b[2Khello!\r\x1b[3C");
}

#[test]
fn unchanged_edit_line_writes_nothing() {
    let mut out = Out::default();
    render(&mut out, "draft", 5);

    assert_eq!(render(&mut out, "draft", 5), "");
}

#[test]
fn appended_lines_still_replace_the_edit_line() {
    let mut out = Out::default();
    render(&mut out, "draft", 5);

    assert_eq!(
        out.render(
            &["Vibe: done".to_owned()],
            Some(("draft".to_owned(), 5)),
            false,
            80,
        ),
        "\r\x1b[2KVibe: done\r\n\r\x1b[2Kdraft\r\x1b[5C"
    );
}
