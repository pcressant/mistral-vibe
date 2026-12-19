//! Writing to the normal terminal buffer: lines appended above one edit line rewritten in place.

use std::io::Write;

use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

/// The edit line on screen: its text and the cursor's column in it.
pub type EditLine = (String, usize);

#[derive(Default)]
pub struct Out {
    shown: Option<EditLine>,
    started: bool,
}

impl Out {
    /// Append `lines` wrapped at `width` so the terminal never cuts a word, ring the bell if asked, then show `edit`.
    pub fn write(&mut self, lines: &[String], edit: Option<EditLine>, bell: bool, width: usize) {
        let text = self.render(lines, edit, bell, width);
        if text.is_empty() {
            return;
        }
        let mut out = std::io::stdout().lock();
        let _ = out.write_all(text.as_bytes());
        let _ = out.flush();
    }

    /// Build this frame's terminal sequence and remember the edit line it shows.
    pub fn render(
        &mut self,
        lines: &[String],
        edit: Option<EditLine>,
        bell: bool,
        width: usize,
    ) -> String {
        if lines.is_empty() && !bell && edit == self.shown && self.started {
            return String::new();
        }
        let mut text = String::new();
        if !self.started {
            // Some startup paths hide the cursor; the screen reader follows it.
            text.push_str("\x1b[?25h");
            self.started = true;
        }
        if !lines.is_empty() {
            if self.shown.take().is_some() {
                text.push_str("\r\x1b[2K");
            }
            for line in lines {
                for wrapped in wrap(line, width) {
                    // Raw mode: every line ends with a carriage return too.
                    text.push_str(&wrapped);
                    text.push_str("\r\n");
                }
            }
        }
        if bell {
            text.push('\x07');
        }
        if edit != self.shown {
            // Always rewrite the full edit line. Screen readers (NVDA on
            // Windows in particular) only re-read a terminal line when its
            // content is rewritten; cursor-move-only or append-only updates
            // leave their model stale (one character on the braille display,
            // selection not tracked). This mirrors what PSReadLine does.
            text.push_str("\r\x1b[2K");
            if let Some((line, column)) = &edit {
                text.push_str(line);
                text.push('\r');
                if *column > 0 {
                    text.push_str(&format!("\x1b[{column}C"));
                }
            }
            self.shown = edit;
        }
        text
    }
}

/// Split `line` at `width` display columns on word boundaries, keeping its indentation and blank
/// lines; a word wider than `width` is cut at `width`.
pub fn wrap(line: &str, width: usize) -> Vec<String> {
    let width = width.max(1);
    let mut out = Vec::new();
    for segment in line.split('\n') {
        let mut current = String::new();
        // Each piece is a word and the space after it, so leading spaces stay as indentation.
        for piece in segment.split_inclusive(' ') {
            let word = piece.trim_end_matches(' ');
            if !current.trim().is_empty() && current.width() + word.width() > width {
                out.push(current.trim_end().to_owned());
                current.clear();
                if word.is_empty() {
                    continue;
                }
            }
            current.push_str(piece);
        }
        out.push(current.trim_end().to_owned());
    }
    out.into_iter().flat_map(|line| cut(&line, width)).collect()
}

/// A word wider than the terminal is cut at the width, unavoidable.
fn cut(line: &str, width: usize) -> Vec<String> {
    let mut parts = vec![String::new()];
    let mut used = 0;
    for c in line.chars() {
        let w = c.width().unwrap_or(0);
        if used + w > width && used > 0 {
            parts.push(String::new());
            used = 0;
        }
        parts.last_mut().expect("never empty").push(c);
        used += w;
    }
    parts
}
