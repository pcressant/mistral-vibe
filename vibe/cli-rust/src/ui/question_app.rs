//! `ask_user_question` bottom-app: a bordered box with optional question tabs, the
//! title, the option rows, a free-text row, an optional submit row, an optional
//! footer note and a hint.

use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::Frame;

use super::bottom_app::Kind;
use super::question_layout::{chrome_gaps, draw_box, visible_folds, Row};
use super::question_other::{self, other_rows};
use super::question_rows::{help_rows, option_prefix, push_option, style_marker, submit_row};
use super::question_tabs::{self, TabRow};
use super::theme;
use crate::app::App;
use crate::question_app::{
    answered_option, current_question, other_option_idx, other_typing, submit_option_idx,
    OtherField,
};
use crate::selection::fold;

/// The box takes at most 70% of the screen height.
const MAX_HEIGHT_RATIO: (u16, u16) = (7, 10);

/// The option on each content row, `None` for the rest.
type OptionRows = Vec<Option<usize>>;
/// The `(row offset, column, width)` chrome cells: option prefixes and scroll arrows.
type ChromeRows = Vec<(u16, u16, u16)>;
/// The `(row offset, gap)` of every row continuing a wrapped line.
type FoldRows = Vec<(u16, u16)>;

/// The two border columns plus the `padding: 0 1` of `#question-app`, split
/// evenly left/right of the content.
const BORDER_WIDTH: u16 = 4;

fn content_width(area: Rect) -> usize {
    area.width.saturating_sub(BORDER_WIDTH) as usize
}

/// Draw the whole screen with the question app replacing the input box.
pub fn draw(app: &mut App, f: &mut Frame, area: Rect) {
    let detached = app.a11y.is_on() && app.question_app.other_detached;
    let text_width = if detached {
        Some(content_width(area) as u16)
    } else {
        other_option_idx(app).map(|idx| question_other::text_width(app, idx, content_width(area)))
    };
    if let Some(text_width) = text_width {
        question_other::follow_caret(app, text_width);
    }
    let tabs = question_tabs::rows(app, content_width(area));
    let (rows, option_rows, chrome, folds, detached_field) = rows(app, &tabs, content_width(area));
    let max_height = (area.height * MAX_HEIGHT_RATIO.0 / MAX_HEIGHT_RATIO.1).max(2);
    let total_rows = rows.len().min(u16::MAX as usize) as u16;
    let box_height = total_rows.saturating_add(2).min(max_height);
    let visible_rows = box_height.saturating_sub(2);
    let draw = |app: &mut App, f: &mut Frame, area: Rect| {
        let content = super::bottom_app::content(area);
        let scroll = app.question_app.list.layout(&option_rows, content) as u16;
        // Keep the detached answer line inside the box viewport while it is open.
        let scroll = match detached_field {
            Some((start, count)) if count > 0 => {
                let bottom = usize::from(start) + count;
                usize::from(scroll).max(bottom.saturating_sub(usize::from(visible_rows))) as u16
            }
            _ => scroll,
        };
        app.question_app.other_field = other_field(
            app,
            &option_rows,
            content,
            scroll,
            text_width,
            detached_field,
        );
        if app.a11y.is_on() && other_typing(app) {
            publish_caret(app, content);
        }
        app.question_app.tab_areas = question_tabs::areas(&tabs, content, scroll);
        app.view.bottom_app_selection_chrome = chrome_gaps(&chrome, content, scroll, visible_rows);
        app.view.bottom_app_selection_folds = visible_folds(&folds, content, scroll, visible_rows);
        draw_box(app, f, area, &rows, scroll, total_rows);
    };
    super::bottom_app::draw(app, f, area, box_height, Kind::Question, draw);
}

/// Park the terminal cursor on the free-text caret, so accessible mode edits the answer line.
fn publish_caret(app: &mut App, content: Rect) {
    let Some(field) = app.question_app.other_field else {
        return;
    };
    let Some(cell) = question_other::caret_cell(app, field, content) else {
        return;
    };
    app.view.cursor_position = Some(cell);
    // The last column can hold a scroll arrow; the caret reads as the text's end there.
    app.view.a11y_regions.field = Some(Rect::new(
        field.x,
        cell.y,
        field.text_width.saturating_sub(1),
        1,
    ));
}

/// Where the free-text field's first wrapped row lands on screen, for click-to-caret.
fn other_field(
    app: &App,
    option_rows: &OptionRows,
    content: Rect,
    scroll: u16,
    text_width: Option<u16>,
    detached_field: Option<(u16, usize)>,
) -> Option<OtherField> {
    if let Some((start, _)) = detached_field {
        let top = i32::try_from(app.question_app.other_scroll).unwrap_or(i32::MAX);
        return Some(OtherField {
            x: content.x,
            y: i32::from(content.y) + i32::from(start) - i32::from(scroll) - top,
            text_width: text_width?,
        });
    }
    let other_idx = other_option_idx(app)?;
    let row = option_rows.iter().position(|idx| *idx == Some(other_idx))?;
    let top = i32::try_from(app.question_app.other_scroll).unwrap_or(i32::MAX);
    Some(OtherField {
        x: content.right().saturating_sub(text_width?),
        y: i32::from(content.y) + i32::try_from(row).unwrap_or(i32::MAX) - i32::from(scroll) - top,
        text_width: text_width?,
    })
}

/// Every content row of the box, in Textual compose order with its margins, the
/// option on each row, selection chrome, and folds.
fn rows(
    app: &App,
    tabs: &[TabRow],
    width: usize,
) -> (
    Vec<Row>,
    OptionRows,
    ChromeRows,
    FoldRows,
    Option<(u16, usize)>,
) {
    let state = &app.question_app;
    let question = current_question(app);
    let multi_selected = state.multi_selections.get(&state.current_question_idx);
    let mut rows: Vec<Row> = Vec::new();
    let mut option_rows: OptionRows = Vec::new();
    let mut chrome: ChromeRows = Vec::new();
    let mut folds: FoldRows = Vec::new();

    if !tabs.is_empty() {
        rows.extend(tabs.iter().map(|(row, _)| row.clone()));
        rows.push(Vec::new());
    }
    let title = theme::text(theme::primary()).add_modifier(Modifier::BOLD);
    push_wrapped(&mut rows, &mut folds, &question.question, title, width);
    let context = question.context.trim();
    if !context.is_empty() {
        push_wrapped(&mut rows, &mut folds, context, theme::muted_style(), width);
    }
    rows.push(Vec::new());

    let answered = answered_option(app, state.current_question_idx);
    for (index, option) in question.options.iter().enumerate() {
        let focused = index == state.list.selected();
        let current = answered == Some(index);
        let prefix = option_prefix(
            index,
            question.multi_select,
            multi_selected.is_some_and(|selections| selections.contains(&index)),
            current,
        );
        let prefix_width = prefix.chars().count() as u16;
        let start = rows.len() as u16;
        option_rows.resize(rows.len(), None);
        chrome.push((start, 0, prefix_width));
        push_option(
            &mut rows,
            &mut folds,
            prefix,
            option,
            option_style(focused),
            width,
        );
        if current {
            style_marker(&mut rows[usize::from(start)]);
        }
        option_rows.resize(rows.len(), Some(index));
    }
    if let Some(other_idx) = other_option_idx(app) {
        option_rows.resize(rows.len(), None);
        let prefix_width = question_other::prefix_width(app, other_idx) as u16;
        for (row, arrow, gap) in other_rows(app, other_idx, width) {
            let at = rows.len() as u16;
            chrome.push((at, 0, prefix_width));
            if arrow {
                chrome.push((at, (width as u16).saturating_sub(1), 1));
            }
            if let Some(gap) = gap {
                folds.push((at, gap));
            }
            option_rows.push(Some(other_idx));
            rows.push(row);
        }
    }
    if let Some(submit_idx) = submit_option_idx(app) {
        rows.push(Vec::new());
        option_rows.resize(rows.len(), None);
        rows.push(submit_row(app));
        option_rows.resize(rows.len(), Some(submit_idx));
    }
    // Accessible mode: the open detached field gets its own rows below the
    // choices, outside the option list.
    let mut detached_field = None;
    if app.a11y.is_on() && state.other_detached {
        let start = rows.len() as u16;
        let field_rows = question_other::detached_rows(app, width);
        let count = field_rows.len();
        for (row, arrow, gap) in field_rows {
            let at = rows.len() as u16;
            if arrow {
                chrome.push((at, (width as u16).saturating_sub(1), 1));
            }
            if let Some(gap) = gap {
                folds.push((at, gap));
            }
            rows.push(row);
            option_rows.push(None);
        }
        detached_field = Some((start, count));
    }
    if let Some(note) = &state.footer_note {
        rows.push(Vec::new());
        push_wrapped(&mut rows, &mut folds, note, footer_note_style(), width);
    }
    rows.push(Vec::new());
    rows.extend(help_rows(app, width as u16));
    option_rows.resize(rows.len(), None);
    (rows, option_rows, chrome, folds, detached_field)
}

/// Push `text` word-wrapped to `width`, one row per line.
fn push_wrapped(rows: &mut Vec<Row>, folds: &mut FoldRows, text: &str, style: Style, width: usize) {
    for (line, gap) in fold::wrap_hard(text, width) {
        if let Some(gap) = gap {
            folds.push((rows.len() as u16, gap));
        }
        rows.push(vec![(line, style)]);
    }
}

/// `.question-footer-note`: italic on truecolor themes, plain dim under `:ansi`.
fn footer_note_style() -> Style {
    if theme::is_ansi() {
        return theme::muted_style();
    }
    theme::text(theme::muted()).add_modifier(Modifier::ITALIC)
}

/// `.question-option` / `.question-option-selected`.
fn option_style(focused: bool) -> Style {
    if focused {
        super::list_cursor::style()
    } else {
        theme::text(theme::foreground())
    }
}
