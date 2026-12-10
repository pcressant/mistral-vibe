//! Writing to the normal terminal buffer: lines appended above one edit line rewritten in place.

use std::io::Write;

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
        if lines.is_empty() && !bell && edit == self.shown && self.started {
            return;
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
        let mut out = std::io::stdout().lock();
        let _ = out.write_all(text.as_bytes());
        let _ = out.flush();
    }
}

/// Split `line` at `width` columns on word boundaries; a word longer than `width` is cut at `width`.
pub fn wrap(line: &str, width: usize) -> Vec<String> {
    let width = width.max(1);
    let mut out = Vec::new();
    for segment in line.split('\n') {
        let mut current = String::new();
        for word in segment.split(' ') {
            let needed = if current.is_empty() {
                word.chars().count()
            } else {
                current.chars().count() + 1 + word.chars().count()
            };
            if needed <= width || current.is_empty() {
                if !current.is_empty() {
                    current.push(' ');
                }
                current.push_str(word);
            } else {
                out.push(std::mem::take(&mut current));
                current.push_str(word);
            }
        }
        if !current.is_empty() {
            out.push(current);
        }
    }
    // A word wider than the terminal is cut at the width, unavoidable.
    out.into_iter()
        .flat_map(|line| {
            let mut parts = Vec::new();
            let mut rest = line.as_str();
            while rest.chars().count() > width {
                let end = rest
                    .char_indices()
                    .nth(width)
                    .map_or(rest.len(), |(i, _)| i);
                parts.push(rest[..end].to_owned());
                rest = &rest[end..];
            }
            parts.push(rest.to_owned());
            parts
        })
        .filter(|line| !line.is_empty())
        .collect()
}
