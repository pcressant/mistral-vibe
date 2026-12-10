//! A tool call as text: one line when it starts, its verdict, result and diff when it ends.

use crate::server::EffectEntry;

const MAX_BODY_LINES: usize = 60;
const MAX_DIFF_LINES: usize = 200;

/// Write what the call owes; `first` when its start line is not written yet. Returns whether it ended.
pub fn write(effect: &EffectEntry, first: bool, lines: &mut Vec<String>) -> bool {
    let summary = summary(effect);
    if !effect.is_terminal() {
        if first && !summary.is_empty() {
            lines.push(format!("Tool: {summary}"));
        }
        return false;
    }
    let verdict = match effect.status() {
        Some("failed") => "Tool failed",
        Some("cancelled" | "skipped") => "Tool skipped",
        _ if !effect.success() => "Tool failed",
        _ => "Tool done",
    };
    lines.push(format!("{verdict}: {summary}"));
    for warning in effect.warnings() {
        lines.push(format!("Warning: {warning}"));
    }
    if let Some(edit) = effect.file_edit_output() {
        diff(&edit, lines);
        return true;
    }
    // A successful call's output stays folded, as in the TUI; failures and answers are read out.
    if verdict == "Tool done" && !effect.is_question() {
        return true;
    }
    let body = effect.body();
    for line in body.iter().take(MAX_BODY_LINES) {
        lines.push(
            format!("{}{}", line.lead.trim(), line.text)
                .trim_end()
                .to_owned(),
        );
    }
    if body.len() > MAX_BODY_LINES {
        lines.push(format!("({} more lines)", body.len() - MAX_BODY_LINES));
    }
    true
}

fn summary(effect: &EffectEntry) -> String {
    let (verb, message, suffix) = effect.summary();
    [verb, message, suffix]
        .iter()
        .filter(|part| !part.is_empty())
        .copied()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Each replaced block as removed (`- `) then added (`+ `) lines, with its line number.
fn diff(edit: &crate::server::FileEditEffectOutput, lines: &mut Vec<String>) {
    let pairs: Vec<(Option<u32>, &str, &str)> = match edit.occurrences.is_empty() {
        true => vec![(
            None,
            edit.old_string.as_deref().unwrap_or_default(),
            edit.new_string.as_deref().unwrap_or_default(),
        )],
        false => edit
            .occurrences
            .iter()
            .map(|o| (o.start_line, o.old_text.as_str(), o.new_text.as_str()))
            .collect(),
    };
    lines.push(format!("Diff of {}, {} change(s):", edit.file, pairs.len()));
    let mut written = 0;
    for (start, old, new) in pairs {
        if let Some(start) = start {
            lines.push(format!("At line {start}:"));
        }
        for (prefix, text) in [("- ", old), ("+ ", new)] {
            for line in text.lines() {
                written += 1;
                if written <= MAX_DIFF_LINES {
                    lines.push(format!("{prefix}{line}"));
                }
            }
        }
    }
    if written > MAX_DIFF_LINES {
        lines.push(format!("({} more diff lines)", written - MAX_DIFF_LINES));
    }
    lines.push("End of diff.".to_owned());
}
