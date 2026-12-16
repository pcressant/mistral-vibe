//! The context gauge as `Tokens: ...` lines.

use super::{Live, Update};
use crate::app::App;
use crate::utils::text::format_compact_count;

/// The context gauge the footer shows: said at start and when its reading changes, but during a
/// turn only once it ends, since every model call of the turn moves it.
pub(super) fn tokens(live: &mut Live, app: &App, update: &mut Update) {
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
