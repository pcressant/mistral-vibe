//! Accessible mode wraps appended lines on word boundaries and says the context gauge.

use vibe_rs::a11y::live::tokens_line;
use vibe_rs::a11y::out::wrap;

#[test]
fn wrap_keeps_short_lines_whole() {
    assert_eq!(wrap("Vibe: bonjour", 80), vec!["Vibe: bonjour"]);
}

#[test]
fn wrap_breaks_on_word_boundaries() {
    assert_eq!(
        wrap("Vibe: un texte un peu long qui depasse", 20),
        vec!["Vibe: un texte un", "peu long qui depasse"]
    );
    assert_eq!(
        wrap("Vibe: un texte un peu long qui depasse", 19),
        vec!["Vibe: un texte un", "peu long qui", "depasse"]
    );
}

#[test]
fn wrap_cuts_a_word_longer_than_the_width() {
    assert_eq!(wrap("abcdefghij", 4), vec!["abcd", "efgh", "ij"]);
}

#[test]
fn wrap_splits_embedded_newlines_and_keeps_blank_ones() {
    assert_eq!(
        wrap("aaa bbb\n\nccc ddd", 4),
        vec!["aaa", "bbb", "", "ccc", "ddd"]
    );
}

#[test]
fn wrap_keeps_indentation() {
    assert_eq!(
        wrap("def f():\n    return 1", 80),
        vec!["def f():", "    return 1"]
    );
    assert_eq!(wrap("    a b c", 6), vec!["    a", "b c"]);
}

#[test]
fn wrap_measures_wide_characters_by_display_width() {
    assert_eq!(wrap("日本語 日本", 7), vec!["日本語", "日本"]);
    assert_eq!(wrap("日本語", 4), vec!["日本", "語"]);
}

#[test]
fn wrap_treats_a_zero_width_as_one() {
    assert_eq!(wrap("ab cd", 0), vec!["a", "b", "c", "d"]);
}

#[test]
fn tokens_line_names_count_window_and_percent() {
    assert_eq!(
        tokens_line((123_456, 200_000), false),
        Some("Tokens: 123k/200k (61%)".to_owned())
    );
}

#[test]
fn tokens_line_marks_an_unmeasured_reading() {
    assert_eq!(
        tokens_line((0, 200_000), true),
        Some("Tokens: –/200k".to_owned())
    );
}

#[test]
fn tokens_line_is_none_without_a_window() {
    assert_eq!(tokens_line((0, 0), false), None);
}
