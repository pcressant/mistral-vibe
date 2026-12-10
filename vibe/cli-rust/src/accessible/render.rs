//! History entries as linear text: one labelled line per event, replies streamed by line.

use std::collections::HashMap;

use serde_json::Value;

use super::lines::say;
use crate::server::{is_discarded_draft, HistoryEntry};
use crate::transcript::apply_json_patch;

const MAX_TRACKED: usize = 512;

/// What was already written for one entry.
#[derive(Default)]
struct Tracked {
    entry: Value,
    printed: usize,
    announced: bool,
}

/// Turns `history/entry*` notifications of one session into appended lines.
#[derive(Default)]
pub struct Renderer {
    session_id: String,
    entries: HashMap<String, Tracked>,
    pub tool_calls: usize,
}

impl Renderer {
    pub fn new(session_id: &str) -> Self {
        Self {
            session_id: session_id.to_owned(),
            ..Default::default()
        }
    }

    pub fn added(&mut self, params: &Value) {
        let Some(entry) = params.get("entry") else {
            return;
        };
        if entry["sessionId"]
            .as_str()
            .is_some_and(|id| id != self.session_id)
        {
            return;
        }
        let Some(id) = entry["id"].as_str() else {
            return;
        };
        if !self.entries.contains_key(id) && self.entries.len() >= MAX_TRACKED {
            return;
        }
        let tracked = self.entries.entry(id.to_owned()).or_default();
        tracked.entry = entry.clone();
        self.show(id);
    }

    pub fn updated(&mut self, params: &Value) {
        let Some(id) = params["entryId"].as_str() else {
            return;
        };
        let Some(tracked) = self.entries.get_mut(id) else {
            return;
        };
        if let Some(ops) = params["patch"].as_array() {
            apply_json_patch(&mut tracked.entry, ops);
        }
        self.show(id);
    }

    fn show(&mut self, id: &str) {
        let Some(tracked) = self.entries.get_mut(id) else {
            return;
        };
        let done = tracked.entry["generationStatus"] == "completed";
        let finished = match tracked.entry["type"].as_str() {
            Some("message") => stream_message(tracked, done),
            Some("reasoning") => announce(tracked, "Thinking...", done),
            Some("effect") => {
                let first = !tracked.announced;
                let finished = show_effect(tracked);
                self.tool_calls += usize::from(first);
                finished
            }
            _ => done,
        };
        if finished {
            self.entries.remove(id);
        }
    }

    /// Forget half-streamed entries, closing any reply cut short.
    pub fn end_turn(&mut self) {
        for tracked in self.entries.values() {
            if tracked.printed > 0 {
                say("");
            }
        }
        self.entries.clear();
        self.tool_calls = 0;
    }
}

/// Stream an assistant reply line by line; return whether it is finished.
fn stream_message(tracked: &mut Tracked, done: bool) -> bool {
    if tracked.entry["role"] != "assistant" {
        return done;
    }
    if is_discarded_draft(&tracked.entry) {
        if tracked.printed > 0 {
            say("");
            say("(Vibe discarded this draft.)");
        }
        return true;
    }
    let HistoryEntry::Message(message) = HistoryEntry::from_value(&tracked.entry) else {
        return done;
    };
    let text = message.text("\n\n");
    let Some(rest) = text.get(tracked.printed..) else {
        return done;
    };
    let ready = match (done, rest.rfind('\n')) {
        (true, _) => rest.len(),
        (false, Some(end)) => end + 1,
        (false, None) => 0,
    };
    let chunk = &rest[..ready];
    if !chunk.trim().is_empty() || (done && tracked.printed > 0) {
        let label = if tracked.printed == 0 { "Vibe: " } else { "" };
        say(&format!("{label}{}", chunk.trim_end_matches('\n')));
    }
    tracked.printed += ready;
    done
}

fn announce(tracked: &mut Tracked, line: &str, done: bool) -> bool {
    if !tracked.announced {
        tracked.announced = true;
        say(line);
    }
    done
}

/// One line when the tool starts, one when it ends; return whether it ended.
fn show_effect(tracked: &mut Tracked) -> bool {
    let entry = &tracked.entry;
    let state = &entry["state"];
    let status = state["status"].as_str().unwrap_or_default();
    if !tracked.announced {
        tracked.announced = true;
        say(&format!("Tool: {}", effect_label(entry)));
    }
    let result = match status {
        "completed" => format!("Tool done: {}", result_text(state)),
        "failed" => format!(
            "Tool failed: {}",
            state["error"]["message"]
                .as_str()
                .unwrap_or("unknown error")
        ),
        "cancelled" => format!("Tool cancelled: {}", state["reason"].as_str().unwrap_or("")),
        "skipped" => format!("Tool skipped: {}", state["reason"].as_str().unwrap_or("")),
        _ => return false,
    };
    say(result.trim_end_matches([' ', ':']));
    for warning in state["display"]["warnings"]
        .as_array()
        .into_iter()
        .flatten()
    {
        if let Some(warning) = warning.as_str() {
            say(&format!("Warning: {warning}"));
        }
    }
    true
}

pub fn effect_label(entry: &Value) -> String {
    let detail = &entry["detail"];
    let status = detail["display"]["statusText"]
        .as_str()
        .filter(|s| !s.is_empty());
    let title = entry["title"].as_str().or(detail["toolName"].as_str());
    status.or(title).unwrap_or("tool call").to_owned()
}

fn result_text(state: &Value) -> String {
    let display = &state["display"];
    let verb = display["verb"].as_str().unwrap_or_default();
    let message = display["message"].as_str().unwrap_or_default();
    format!("{verb} {message}").trim().to_owned()
}

/// Print a resumed session's earlier messages, so the scrollback holds them.
pub fn replay(history: &Value) {
    let entries = history.as_array().into_iter().flatten();
    let mut shown = false;
    for entry in entries {
        let line = match HistoryEntry::from_value(entry) {
            HistoryEntry::Message(message) if !is_discarded_draft(entry) => {
                let label = match message.role.as_str() {
                    "user" => "You",
                    "assistant" => "Vibe",
                    _ => continue,
                };
                format!("{label}: {}", message.text("\n\n"))
            }
            _ if entry["type"] == "effect" => format!("Tool: {}", effect_label(entry)),
            _ => continue,
        };
        if !shown {
            say("Previous conversation:");
            shown = true;
        }
        say(&line);
    }
    if shown {
        say("End of previous conversation.");
    }
}
