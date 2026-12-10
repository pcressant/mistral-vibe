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
    /// Append `lines`, ring the bell if asked, then show `edit` with the cursor on its column.
    pub fn write(&mut self, lines: &[String], edit: Option<EditLine>, bell: bool) {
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
                // Raw mode: every line ends with a carriage return too.
                text.push_str(&line.replace('\n', "\r\n"));
                text.push_str("\r\n");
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
