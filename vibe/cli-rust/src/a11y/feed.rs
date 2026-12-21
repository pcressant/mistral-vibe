//! The conversation as appended text: each transcript entry written once, replies streamed by line.

use std::collections::{HashMap, HashSet};

use super::effect_text;
use crate::server::{HistoryEntry, MessageEntry};
use crate::transcript::{Transcript, TranscriptEntry};

#[derive(Default)]
pub struct Feed {
    revision: Option<u64>,
    /// Entries fully written.
    done: HashSet<String>,
    /// Bytes of a streaming reply already written.
    streamed: HashMap<String, usize>,
    /// Tool calls whose start line is written.
    started: HashSet<String>,
}

impl Feed {
    /// The lines owed since the last call.
    pub fn collect(&mut self, transcript: &Transcript) -> Vec<String> {
        let revision = transcript.revision();
        if self.revision == Some(revision) {
            return Vec::new();
        }
        self.revision = Some(revision);
        let mut lines = Vec::new();
        for entry in transcript.lines_from(0) {
            if self.done.contains(entry.id) {
                continue;
            }
            if self.write(&entry, &mut lines) {
                self.streamed.remove(entry.id);
                self.done.insert(entry.id.to_owned());
            }
        }
        self.forget_gone(transcript);
        lines
    }

    /// Drop what a `/clear`, `/new` or session switch took out of the transcript, so the sets stay
    /// its size. An empty transcript keeps them: an optimistic `/clear` that fails restores the
    /// conversation, which must not be read again.
    fn forget_gone(&mut self, transcript: &Transcript) {
        if transcript.is_empty() {
            return;
        }
        self.done.retain(|id| transcript.contains(id));
        self.started.retain(|id| transcript.contains(id));
        self.streamed.retain(|id, _| transcript.contains(id));
    }

    /// Write what `entry` owes; return whether it is finished.
    fn write(&mut self, entry: &TranscriptEntry<'_>, lines: &mut Vec<String>) -> bool {
        match entry.entry {
            HistoryEntry::Message(message) => self.message(entry, message, lines),
            HistoryEntry::Reasoning(reasoning) => {
                let done = reasoning.generation_status.as_deref() != Some("in_progress");
                if self.started.insert(entry.id.to_owned()) {
                    lines.push("Thinking...".to_owned());
                }
                done
            }
            HistoryEntry::Effect(effect) => {
                let first = self.started.insert(entry.id.to_owned());
                effect_text::write(effect, first, lines)
            }
            HistoryEntry::Checkpoint(checkpoint) => {
                if let Some(message) = checkpoint.message.as_deref().filter(|m| !m.is_empty()) {
                    lines.push(message.to_owned());
                }
                true
            }
            HistoryEntry::Notice(notice) => {
                let level = match notice.level.as_str() {
                    "error" => "Error",
                    "warning" => "Warning",
                    _ => "Notice",
                };
                lines.push(format!("{level}: {}", notice.message));
                true
            }
            HistoryEntry::AgentResult(result) => {
                let text = result.output.as_deref().or(result.message.as_deref());
                lines.push(format!(
                    "Subagent {}: {}",
                    result.agent_path,
                    text.unwrap_or("")
                ));
                true
            }
            HistoryEntry::Interrupt(_) => {
                lines.push("Interrupted.".to_owned());
                true
            }
            HistoryEntry::Callback(_) | HistoryEntry::Unknown => true,
        }
    }

    fn message(
        &mut self,
        entry: &TranscriptEntry<'_>,
        message: &MessageEntry,
        lines: &mut Vec<String>,
    ) -> bool {
        let done = message.generation_status.as_deref() != Some("in_progress");
        let text = message.text("\n\n");
        let label = match message.role.as_str() {
            // A queued prompt is written once the turn takes it.
            "user" if entry.pending => return false,
            "user" => "You: ",
            "assistant" => "Vibe: ",
            "command_status" => "Done: ",
            "command_warning" | "warning" => "Warning: ",
            "command_error" => "Error: ",
            "system" => return true,
            _ => "",
        };
        let printed = self.streamed.get(entry.id).copied().unwrap_or(0);
        let Some(rest) = text.get(printed..) else {
            return done;
        };
        // A reply is written by whole lines while it streams.
        let ready = match (done, rest.rfind('\n')) {
            (true, _) => rest.len(),
            (false, Some(end)) => end + 1,
            (false, None) => 0,
        };
        let chunk = rest[..ready].trim_end_matches('\n');
        if !chunk.trim().is_empty() {
            let label = if printed == 0 { label } else { "" };
            lines.push(format!("{label}{chunk}"));
        }
        self.streamed.insert(entry.id.to_owned(), printed + ready);
        done
    }
}

#[cfg(test)]
mod tests;
