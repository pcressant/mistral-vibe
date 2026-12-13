//! The live part of the frame as text: the open window's rows, its selection, the prompt line, the status.

use std::time::{Duration, Instant};

use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};

use super::out::EditLine;
use super::scrape::{self, Row};
use crate::agents;
use crate::app::{App, Status};
use crate::clock::UiInstant;
use crate::focus::Focus;
use crate::utils::text::format_compact_count;

const MAX_ANNOUNCED: usize = 60;
/// While a turn runs, a changed status waits this long, and the same one repeats after `PROGRESS_EVERY`.
const BUSY_STATUS_GAP: Duration = Duration::from_secs(10);
const PROGRESS_EVERY: Duration = Duration::from_secs(30);
/// Key hints the loading row shows beside the status.
const HINTS: [&str; 1] = ["⌕ search"];

#[derive(Default)]
pub struct Live {
    focus: Option<Focus>,
    /// The window's rows last announced, digits dropped so timers do not repeat them.
    rows: Vec<String>,
    selected: Option<String>,
    status: String,
    mode: String,
    tokens: String,
    status_at: Option<Instant>,
    busy_since: Option<UiInstant>,
}

#[derive(Default)]
pub struct Update {
    pub lines: Vec<String>,
    pub edit: Option<EditLine>,
    pub bell: bool,
}

pub fn update(live: &mut Live, app: &App, buffer: &Buffer, caret: Option<Position>) -> Update {
    let mut update = Update::default();
    status(live, app, buffer, &mut update);
    mode(live, app, &mut update);
    turn(live, app, &mut update);
    tokens(live, app, &mut update);
    let focus = app.focus();
    let composer = focus == Focus::Composer;
    let regions = app.view.a11y_regions;
    let window = regions.popup.or(app.view.bottom_app.map(|(_, rect)| rect));
    let rows = match window {
        Some(rect) => scrape::rows(buffer, rect),
        None => outside(buffer, app, composer),
    };
    if live.focus != Some(focus) {
        if matches!(focus, Focus::Approval | Focus::Question) {
            update.bell = true;
        }
        if !composer {
            update
                .lines
                .push(format!("{}:", words(&format!("{focus:?}"))));
        } else if live.focus.is_some() {
            update.lines.push("Back to the prompt.".to_owned());
        }
        live.focus = Some(focus);
        live.rows.clear();
        live.selected = None;
    }
    let caret_row = caret.and_then(|at| rows.iter().find(|row| row.y == at.y));
    if !composer {
        announce_rows(live, &rows, caret_row.map(|row| row.y), &mut update);
    }
    let selected = rows.iter().find_map(|row| row.selected.clone());
    let selection_changed = selected != live.selected;
    live.selected = selected.clone();
    update.edit = match (caret, composer) {
        (Some(at), true) => prompt_line(app, buffer, at),
        (Some(at), false) if caret_row.is_some() => field_line(buffer, window, at),
        _ => None,
    };
    match (&selected, update.edit.is_some()) {
        (Some(text), true) if selection_changed => update.lines.push(format!("Selected: {text}")),
        (Some(text), false) => update.edit = Some((format!("Selected: {text}"), 0)),
        _ => {}
    }
    update
}

/// Announce the columns that are new since the last frame, row by row; on opening, all of them.
pub(super) fn announce_rows(
    live: &mut Live,
    rows: &[Row],
    caret_y: Option<u16>,
    update: &mut Update,
) {
    let keys: Vec<String> = rows
        .iter()
        .flat_map(|row| row.segments.iter().map(|s| without_digits(s)))
        .collect();
    if keys == live.rows {
        return;
    }
    let mut fresh = Vec::new();
    for row in rows.iter().filter(|row| Some(row.y) != caret_y) {
        let new: Vec<&str> = row
            .segments
            .iter()
            .filter(|s| !live.rows.contains(&without_digits(s)))
            .map(String::as_str)
            .collect();
        if new.is_empty() {
            continue;
        }
        let mark = if row.selected.is_some() {
            "Selected: "
        } else {
            ""
        };
        fresh.push(format!("{mark}{}", new.join(" | ")));
    }
    let extra = fresh.len().saturating_sub(MAX_ANNOUNCED);
    update.lines.extend(fresh.into_iter().take(MAX_ANNOUNCED));
    if extra > 0 {
        update.lines.push(format!("({extra} more lines)"));
    }
    live.rows = keys;
}

/// The rows outside the transcript, loading row and footer: pages, rail windows, the suggestion list.
fn outside(buffer: &Buffer, app: &App, composer: bool) -> Vec<Row> {
    let regions = app.view.a11y_regions;
    let input = composer.then_some(app.view.input_area);
    let skipped = [
        regions.transcript,
        Some(regions.loading),
        Some(regions.footer),
        input,
    ];
    scrape::rows(buffer, buffer.area)
        .into_iter()
        .filter(|row| {
            !skipped
                .iter()
                .flatten()
                .any(|rect| rect.height > 0 && row.y >= rect.top() && row.y < rect.bottom())
        })
        .collect()
}

/// The composer row under the caret, with the cursor on its column.
fn prompt_line(app: &App, buffer: &Buffer, at: Position) -> Option<EditLine> {
    let input = app.view.input_area;
    let (left, right) = (input.x + 1, input.right().saturating_sub(1));
    let (text, column) = field(buffer, at, left, right)?;
    // The mode marker (`> `, `/ `, `! `) is painted apart from the text: the first line says it.
    if at.y > input.y + 1 {
        return Some((text, column));
    }
    let marker = app.chat_input.mode.marker();
    Some((format!("{marker}{text}"), column + marker.chars().count()))
}

/// A text field inside a window: its row under the caret.
fn field_line(buffer: &Buffer, window: Option<Rect>, at: Position) -> Option<EditLine> {
    let area = window.unwrap_or(buffer.area);
    field(buffer, at, area.x + 1, area.right().saturating_sub(1))
}

fn field(buffer: &Buffer, at: Position, left: u16, right: u16) -> Option<EditLine> {
    let raw: Vec<char> = scrape::span(buffer, at.y, left, right)
        .chars()
        .map(scrape::speakable)
        .collect();
    let column = usize::from(at.x.saturating_sub(left)).min(raw.len());
    let end = raw
        .iter()
        .rposition(|c| !c.is_whitespace())
        .map_or(0, |i| i + 1);
    let end = end.max(column);
    let start = raw[..column]
        .iter()
        .take_while(|c| c.is_whitespace())
        .count();
    let start = start.min(column);
    let text: String = raw[start..end].iter().collect();
    Some((text, column - start))
}

/// The loading row: say it when its words change, not when its timer ticks.
fn status(live: &mut Live, app: &App, buffer: &Buffer, update: &mut Update) {
    // A centered modal paints over the loading row.
    if app.view.a11y_regions.popup.is_some() {
        return;
    }
    let area = app.view.a11y_regions.loading;
    let text = scrape::rows(buffer, area)
        .into_iter()
        .flat_map(|row| row.segments)
        .filter(|segment| !HINTS.contains(&segment.as_str()))
        .collect::<Vec<_>>()
        .join(" | ");
    let text = text.trim();
    let key = without_digits(text);
    let since = live.status_at.map(|at| crate::clock::real_now() - at);
    let busy = matches!(app.session.status, Status::Generating { .. });
    let due = match (busy, since) {
        (false, _) | (true, None) => key != live.status,
        (true, Some(since)) => {
            (key != live.status && since >= BUSY_STATUS_GAP) || since >= PROGRESS_EVERY
        }
    };
    if !due {
        return;
    }
    live.status = key;
    live.status_at = Some(crate::clock::real_now());
    if !text.is_empty() {
        update.lines.push(format!("Status: {text}"));
    }
}

/// The agent and approval policy the prompt's title shows: said at start and on each change.
fn mode(live: &mut Live, app: &App, update: &mut Update) {
    let policy =
        agents::indicator_policy_name(agents::displayed(app), agents::bypass_tool_permissions(app));
    let agent = agents::indicator_agent_name(app).map(|agent| format!("{agent}, "));
    let mode = format!("{}{policy}", agent.unwrap_or_default());
    if policy.is_empty() || mode == live.mode {
        return;
    }
    update.lines.push(format!("Mode: {mode}"));
    live.mode = mode;
}

/// The context gauge the footer shows: said at start and when its reading changes, but during a
/// turn only once it ends, since every model call of the turn moves it.
fn tokens(live: &mut Live, app: &App, update: &mut Update) {
    if live.busy_since.is_some() && !live.tokens.is_empty() {
        return;
    }
    let Some(line) = tokens_line(app.session.tokens, app.session.context_unmeasured) else {
        return;
    };
    if line == live.tokens {
        return;
    }
    update.lines.push(line.clone());
    live.tokens = line;
}

/// `Tokens: 12.3k/200k (6%)`, or `Tokens: –/200k` after a compaction reset; `None` without a window.
pub fn tokens_line((current, max): (u64, u64), unmeasured: bool) -> Option<String> {
    if max == 0 {
        return None;
    }
    if unmeasured {
        return Some(format!("Tokens: –/{}", format_compact_count(max)));
    }
    let percent = (current as f64 / max as f64 * 100.0).min(100.0) as u64;
    Some(format!(
        "Tokens: {}/{} ({percent}%)",
        format_compact_count(current),
        format_compact_count(max)
    ))
}

/// The end of a turn: one line and the bell, since Vibe now waits for the user.
fn turn(live: &mut Live, app: &App, update: &mut Update) {
    match (&app.session.status, live.busy_since) {
        (Status::Generating { since }, None) => live.busy_since = Some(*since),
        (Status::Generating { .. }, Some(_)) => {}
        (_, Some(since)) => {
            live.busy_since = None;
            let seconds = crate::clock::since(since).as_secs();
            update.lines.push(format!("Turn finished ({seconds} s)."));
            update.bell = true;
        }
        (_, None) => {}
    }
}

fn without_digits(text: &str) -> String {
    text.chars().filter(|c| !c.is_ascii_digit()).collect()
}

/// `ModelPicker` as `Model picker`.
fn words(name: &str) -> String {
    let mut out = String::new();
    for (i, c) in name.chars().enumerate() {
        if c.is_uppercase() && i > 0 {
            out.push(' ');
            out.extend(c.to_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}
