//! A window opened over another one, like the `/config` edit modal: read from its top, and silent on closing.

use ratatui::layout::Rect;

use super::{without_digits, Live, Row};

/// Follow a change of the window read within one focus.
pub(super) fn follow(live: &mut Live, window: Option<Rect>, rows: &[Row]) {
    let last = std::mem::replace(&mut live.window, window);
    let (Some(old), Some(new)) = (last, window) else {
        return;
    };
    if old == new {
        return;
    }
    if old.intersection(new) == new {
        live.rows.clear();
        live.selected = None;
        return;
    }
    if new.intersection(old) == old {
        // Back to the window underneath: its rows were read already, its selection is said again.
        live.rows = rows
            .iter()
            .flat_map(|row| row.segments.iter().map(|s| without_digits(s)))
            .collect();
        live.selected = None;
    }
}
