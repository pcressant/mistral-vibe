//! The exact action an approval asks about: the command, the diff, the file content.

use serde_json::Value;

use super::lines::say;
use crate::server::ApprovalEffect;

const MAX_LINES: usize = 400;

pub fn print(effect: &ApprovalEffect) {
    let input = &effect.input;
    let text = |key: &str| input.get(key).and_then(Value::as_str);
    match effect.kind.as_str() {
        "shell" => {
            if let Some(command) = text("command") {
                say("Command:");
                lines(command, "");
            }
        }
        "file_write" => {
            let content = text("content").unwrap_or_default();
            let count = content.lines().count();
            say(&format!(
                "Write file: {} ({count} lines)",
                text("filePath").unwrap_or("?")
            ));
            lines(content, "+ ");
        }
        "file_edit" => edit(input),
        _ => fields(input),
    }
}

/// A replacement as removed (`- `) and added (`+ `) lines, one block per change.
fn edit(input: &Value) {
    let path = input.get("filePath").and_then(Value::as_str).unwrap_or("?");
    let changes: Vec<&Value> = match input.get("changes").and_then(Value::as_array) {
        Some(changes) => changes.iter().collect(),
        None => vec![input],
    };
    say(&format!("Edit file: {path}, {} change(s)", changes.len()));
    for (i, change) in changes.iter().enumerate() {
        let old = change
            .get("oldString")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let new = change
            .get("newString")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let all = change.get("replaceAll").and_then(Value::as_bool) == Some(true);
        let scope = if all { ", every occurrence" } else { "" };
        say(&format!(
            "Change {}{scope}: {} line(s) removed, {} line(s) added",
            i + 1,
            old.lines().count(),
            new.lines().count()
        ));
        lines(old, "- ");
        lines(new, "+ ");
    }
    say("End of diff.");
}

fn fields(input: &Value) {
    let Some(map) = input.as_object() else {
        return;
    };
    for (key, value) in map {
        match value.as_str() {
            Some(text) if !text.contains('\n') => say(&format!("{key}: {text}")),
            Some(text) => {
                say(&format!("{key}:"));
                lines(text, "");
            }
            None => say(&format!("{key}: {value}")),
        }
    }
}

fn lines(text: &str, prefix: &str) {
    let total = text.lines().count();
    for line in text.lines().take(MAX_LINES) {
        say(&format!("{prefix}{line}"));
    }
    if total > MAX_LINES {
        say(&format!("({} more lines not shown)", total - MAX_LINES));
    }
}
