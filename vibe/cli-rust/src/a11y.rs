//! Accessible mode: the full TUI, presented as plain text in the normal terminal buffer.
//!
//! The UI still lays out and paints every frame, so every command, picker and prompt works as
//! usual; the backend is muted and this presenter writes the conversation once, in order, with the
//! live window's rows, its selection and the prompt line as text a screen reader can follow.

mod effect_text;
mod feed;
pub mod live;
pub mod out;
pub mod scrape;
pub mod screen;

use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};

use crate::app::App;

pub const ENV_VAR: &str = "VIBE_ACCESSIBLE";

/// Where this frame painted the regions the presenter reads around.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Regions {
    pub transcript: Option<Rect>,
    pub loading: Rect,
    /// The spinner line inside `loading`: a running turn's label, timer and hints.
    pub spinner: Rect,
    pub footer: Rect,
    /// A centered modal over the session screen (`/config`, release notes).
    pub popup: Option<Rect>,
    /// The text field a window edits (the `/config` draft): the edit line reads it alone.
    pub field: Option<Rect>,
}

#[derive(Default)]
pub struct A11y {
    on: bool,
    feed: feed::Feed,
    live: live::Live,
    screen: screen::Screen,
    out: out::Out,
}

impl A11y {
    pub fn enable(&mut self) {
        self.on = true;
    }

    pub fn is_on(&self) -> bool {
        self.on
    }
}

/// Where accessible mode was turned on, or `None` when it is off.
pub fn source(flag: bool) -> Option<&'static str> {
    if flag {
        return Some("--accessible");
    }
    let value = std::env::var(ENV_VAR).unwrap_or_default();
    let value = value.trim().to_ascii_lowercase();
    let off = matches!(value.as_str(), "" | "0" | "false" | "no" | "off");
    (!off).then_some(ENV_VAR)
}

/// The startup line that confirms the mode and names its source.
pub fn announce(source: &str) {
    println!("Accessible mode: on (from {source}). Vibe writes plain text; the bell rings when it waits for you.");
}

/// Write what this frame changed: new conversation lines, the live window, the prompt line.
pub fn present(app: &mut App, buffer: &Buffer, caret: Option<Position>) {
    if !app.a11y.on {
        return;
    }
    let mut state = std::mem::take(&mut app.a11y);
    let mut lines = state.feed.collect(&app.view.transcript);
    let update = live::update(&mut state.live, app, buffer, caret);
    lines.extend(update.lines);
    state
        .out
        .write(&lines, update.edit, update.bell, buffer.area.width as usize);
    app.a11y = state;
}

/// Write what a full-screen surface's frame changed, from the marks it left in `app.view.a11y_marks`.
pub fn present_screen(app: &mut App, buffer: &Buffer) {
    if !app.a11y.on {
        return;
    }
    let marks = std::mem::take(&mut app.view.a11y_marks);
    let state = &mut app.a11y;
    let update = screen::update(&mut state.screen, buffer, marks);
    state.out.write(
        &update.lines,
        update.edit,
        update.bell,
        buffer.area.width as usize,
    );
}
