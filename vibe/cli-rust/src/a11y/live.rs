//! The live part of the frame as text: the open window's rows, its selection, the prompt line, the status.

use std::time::Duration;

use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};

use super::out::EditLine;
use super::scrape::{self, Row};
use crate::agents;
use crate::app::{App, Status};
use crate::clock::UiInstant;
use crate::focus::Focus;
use crate::ui::loading::RETRYING_LOADING_STATUS;

mod nested;
mod tokens;

use tokens::tokens;
pub use tokens::tokens_line;

const MAX_ANNOUNCED: usize = 60;
/// While a turn runs, a changed status waits this long after the last one.
const BUSY_STATUS_GAP: Duration = Duration::from_secs(10);
/// Key hints the loading row shows beside the status.
const HINTS: [&str; 1] = ["⌕ search"];

#[derive(Default)]
pub struct Live {
    focus: Option<Focus>,
    /// The window read last frame, to tell a window opened over it.
    window: Option<Rect>,
    /// The window's rows last announced, digits dropped so timers do not repeat them.
    rows: Vec<String>,
    selected: Option<String>,
    status: String,
    mode: String,
    tokens: String,
    status_at: Option<UiInstant>,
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
            update.lines.push(format!("{}:", window_name(focus)));
        } else if live.focus.is_some() {
            update.lines.push("Back to the prompt.".to_owned());
        }
        live.focus = Some(focus);
        live.rows.clear();
        live.selected = None;
        live.window = window;
    } else {
        nested::follow(live, window, &rows);
    }
    let caret_row = caret.and_then(|at| rows.iter().find(|row| row.y == at.y));
    if !composer {
        announce_rows(live, &rows, caret_row.map(|row| row.y), &mut update);
    }
    // The row under the caret is the line being edited, not a selection.
    let selected = rows
        .iter()
        .filter(|row| Some(row.y) != caret.map(|at| at.y))
        .find_map(|row| row.selected.clone());
    let selection_changed = selected != live.selected;
    live.selected = selected.clone();
    update.edit = match (caret, composer) {
        (Some(at), true) => prompt_line(app, buffer, at),
        // An emptied field has no painted row, but is still the line being edited.
        (Some(at), false) if caret_row.is_some() || regions.field.is_some() => {
            field_line(buffer, regions.field, window, at)
        }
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

/// A text field inside a window: its row under the caret, within the field's own box when known.
fn field_line(
    buffer: &Buffer,
    field_box: Option<Rect>,
    window: Option<Rect>,
    at: Position,
) -> Option<EditLine> {
    if let Some(area) = field_box {
        return field(buffer, at, area.x, area.right());
    }
    let area = window.unwrap_or(buffer.area);
    field(buffer, at, area.x + 1, area.right().saturating_sub(1))
}

fn field(buffer: &Buffer, at: Position, left: u16, right: u16) -> Option<EditLine> {
    let raw: Vec<char> = scrape::span(buffer, at.y, left, right)
        .chars()
        .map(scrape::speakable)
        .collect();
    // The caret's column counts characters, so a wide one before it counts once.
    let column = scrape::span(buffer, at.y, left, at.x.max(left))
        .chars()
        .count()
        .min(raw.len());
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

/// The loading row: say it when its words change, not when its timer ticks. A running turn's spinner
/// line is left out, since the conversation already tells its progress; only a retry is said.
fn status(live: &mut Live, app: &App, buffer: &Buffer, update: &mut Update) {
    // A centered modal paints over the loading row.
    if app.view.a11y_regions.popup.is_some() {
        return;
    }
    let area = app.view.a11y_regions.loading;
    let busy = matches!(app.session.status, Status::Generating { .. });
    let quiet = busy && app.view.loading.label() != RETRYING_LOADING_STATUS;
    let spinner = app.view.a11y_regions.spinner;
    let row = match quiet {
        true => without(buffer, area, spinner),
        false => scrape::rows(buffer, area),
    };
    let text = row
        .into_iter()
        .flat_map(|row| row.segments)
        .filter(|segment| !HINTS.contains(&segment.as_str()))
        .collect::<Vec<_>>()
        .join(" | ");
    let text = text.trim();
    let key = without_digits(text);
    if key == live.status {
        return;
    }
    // An emptied row says nothing, so it neither waits nor delays the next status.
    if text.is_empty() {
        live.status = key;
        return;
    }
    let recent = |at| crate::clock::since(at) < BUSY_STATUS_GAP;
    if busy && live.status_at.is_some_and(recent) {
        return;
    }
    live.status = key;
    live.status_at = Some(crate::clock::now());
    update.lines.push(format!("Status: {text}"));
}

/// The rows of `area` with the cells of `hole` blanked.
fn without(buffer: &Buffer, area: Rect, hole: Rect) -> Vec<Row> {
    let area = area.intersection(buffer.area);
    let mut kept = Buffer::empty(area);
    for at in area.positions().filter(|at| !hole.contains(*at)) {
        kept[at] = buffer[at].clone();
    }
    scrape::rows(&kept, area)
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

/// The window a focus names, as speech says it: acronyms spelled, others split into words.
fn window_name(focus: Focus) -> String {
    match focus {
        Focus::Mcp => "MCP servers".to_owned(),
        Focus::McpOAuth => "MCP sign-in".to_owned(),
        Focus::OidcRecovery => "Sign-in recovery".to_owned(),
        Focus::OidcMigration => "Sign-in migration".to_owned(),
        Focus::UsageApp => "Usage".to_owned(),
        Focus::ContextApp => "Context".to_owned(),
        Focus::VoiceApp => "Voice".to_owned(),
        Focus::BranchApp => "Branch".to_owned(),
        Focus::SessionsPage => "Sessions".to_owned(),
        Focus::Config => "Settings".to_owned(),
        focus => words(&format!("{focus:?}")),
    }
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
