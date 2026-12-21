//! A frame region as text rows: decoration removed, columns split, the focused list row found.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Modifier;

use crate::terminal_hyperlinks::label;
use crate::ui::list_cursor;
use unicode_width::UnicodeWidthStr;

/// One painted row of a region.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub y: u16,
    /// The row's columns, split where wide spacing or a border separates them.
    pub segments: Vec<String>,
    /// The text under the list cursor bar (or a reversed label), when the row has one.
    pub selected: Option<String>,
}

impl Row {
    pub fn text(&self) -> String {
        self.segments.join(" | ")
    }
}

/// The non-empty rows of `area`, cleaned for speech and braille.
pub fn rows(buffer: &Buffer, area: Rect) -> Vec<Row> {
    let area = area.intersection(buffer.area);
    (area.top()..area.bottom())
        .filter_map(|y| row(buffer, area, y))
        .collect()
}

fn row(buffer: &Buffer, area: Rect, y: u16) -> Option<Row> {
    let bar = list_cursor::bar_color();
    let (mut raw, mut barred, mut reversed) = (String::new(), String::new(), String::new());
    for (x, symbol) in cells(buffer, y, area.left(), area.right()) {
        let cell = &buffer[(x, y)];
        raw.push_str(symbol);
        if cell.bg == bar {
            barred.push_str(symbol);
        }
        if cell.modifier.contains(Modifier::REVERSED) {
            reversed.push_str(symbol);
        }
    }
    let segments: Vec<String> = split(&raw).into_iter().filter(|s| !s.is_empty()).collect();
    if segments.is_empty() {
        return None;
    }
    // One highlighted cell is a text field's caret, not a selection.
    let label = |text: String| Some(text).filter(|text| text.chars().count() > 1);
    let selected = label(clean(&barred)).or(label(clean(&reversed)));
    Some(Row {
        y,
        segments,
        selected,
    })
}

/// Columns of a raw row: vertical borders and runs of three or more spaces separate them.
fn split(raw: &str) -> Vec<String> {
    let spaced: String = raw.chars().map(column_break).collect();
    spaced.split('\u{0}').flat_map(columns).collect()
}

fn column_break(c: char) -> char {
    match c {
        '│' | '┃' | '║' | '╎' | '┆' => '\u{0}',
        c => c,
    }
}

fn columns(raw: &str) -> Vec<String> {
    let mapped: String = raw.chars().map(speakable).collect();
    mapped
        .split("   ")
        .map(words)
        .filter(|part| !part.is_empty())
        .collect()
}

/// The raw text of row `y` between columns `from` and `to`, decoration kept in place.
pub fn span(buffer: &Buffer, y: u16, from: u16, to: u16) -> String {
    cells(buffer, y, from, to)
        .map(|(_, symbol)| symbol)
        .collect()
}

/// The visible cells of row `y` between `from` and `to`, with their column and text. The cells a
/// wide character covers are skipped: they hold a blank that is not on screen.
fn cells(buffer: &Buffer, y: u16, from: u16, to: u16) -> impl Iterator<Item = (u16, &str)> {
    let area = buffer.area;
    let (from, to) = match y < area.bottom() {
        true => (from.max(area.left()), to.min(area.right())),
        false => (0, 0),
    };
    let mut covered = 0;
    (from..to).filter_map(move |x| {
        if covered > 0 {
            covered -= 1;
            return None;
        }
        let symbol = label(buffer[(x, y)].symbol());
        covered = symbol.width().saturating_sub(1);
        Some((x, symbol))
    })
}

/// Drop drawing glyphs a screen reader would spell out; wide gaps become ` | `.
pub fn clean(raw: &str) -> String {
    columns(
        &raw.chars()
            .map(column_break)
            .map(|c| match c {
                '\u{0}' => ' ',
                c => c,
            })
            .collect::<String>(),
    )
    .join(" | ")
}

/// Collapse spacing; text opening with the current-value marker says so in words.
fn words(part: &str) -> String {
    let text = part.split_whitespace().collect::<Vec<_>>().join(" ");
    match text.strip_prefix(CURRENT) {
        Some(rest) if !rest.trim().is_empty() => format!("{} (current)", rest.trim()),
        _ => text,
    }
}

/// The list convention's current-value marker (`ui::list_cursor::CURRENT`).
const CURRENT: &str = "\u{203A}";

/// A glyph as speech should meet it: borders, bars, braille art and spinners become spaces.
pub fn speakable(c: char) -> char {
    match c {
        // Box drawing, block elements and gauges.
        '\u{2500}'..='\u{259F}' => ' ',
        // Braille patterns: the spinner and the banner art.
        '\u{2800}'..='\u{28FF}' => ' ',
        // Scrollbar thumbs, pulse dots and the arrows cursors draw.
        '▲' | '▼' | '◀' | '▶' | '▴' | '▾' | '◂' | '▸' | '●' | '○' | '◉' | '◌' | '·' | '∙' => {
            ' '
        }
        '»' => '>',
        '‹' | '«' => '<',
        c => c,
    }
}
