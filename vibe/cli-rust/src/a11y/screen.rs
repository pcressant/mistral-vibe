//! Full-screen surfaces (the onboarding wizard) as text: their rows, the chosen option, the field under the caret.

use ratatui::buffer::Buffer;

use super::live::{self, Live, Update};
use super::out::EditLine;
use super::scrape;

/// What a full-screen surface marks while it paints, since its own chrome shows it only by color.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Marks {
    /// The screen shown: a new one is read from its top.
    pub page: String,
    pub selected: Option<String>,
    pub edit: Option<Field>,
}

/// The text field being edited: its painted row, said as one line with the cursor on `column`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    pub row: u16,
    pub text: String,
    pub column: usize,
}

#[derive(Default)]
pub struct Screen {
    page: String,
    live: Live,
    selected: Option<String>,
}

pub fn update(screen: &mut Screen, buffer: &Buffer, marks: Marks) -> Update {
    let mut update = Update::default();
    if screen.page != marks.page {
        *screen = Screen {
            page: marks.page,
            ..Screen::default()
        };
    }
    let rows = scrape::rows(buffer, buffer.area);
    let caret_row = marks.edit.as_ref().map(|field| field.row);
    live::announce_rows(&mut screen.live, &rows, caret_row, &mut update);
    let edit: Option<EditLine> = marks.edit.map(|field| (field.text, field.column));
    let selected = marks.selected;
    // A label scrolling into a picker's box is said by `Selected:` alone.
    update.lines.retain(|line| Some(line) != selected.as_ref());
    let changed = selected != screen.selected;
    update.edit = match (&selected, edit) {
        (Some(text), Some(edit)) => {
            if changed {
                update.lines.push(format!("Selected: {text}"));
            }
            Some(edit)
        }
        (Some(text), None) => Some((format!("Selected: {text}"), 0)),
        (None, edit) => edit,
    };
    screen.selected = selected;
    update
}
